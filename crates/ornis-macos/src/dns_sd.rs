//! Multicast DNS through mDNSResponder, with the DNS-SD API of the system (`dns_sd.h`): a query
//! of the address of a host name, and the registration of the address records of a host name.

use std::ffi::{CString, c_char, c_int, c_void};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

/// `DNSServiceRef` and `DNSRecordRef`: opaque handles of mDNSResponder.
type ServiceRef = *mut c_void;
/// A record of a connection.
type RecordRef = *mut c_void;
/// `kDNSServiceFlagsUnique`: the record is this host's alone, so mDNSResponder probes it.
const FLAG_UNIQUE: u32 = 0x20;
/// `kDNSServiceFlagsTimeout`: a query ends with `ERROR_TIMEOUT` when nobody answers.
const FLAG_TIMEOUT: u32 = 0x1_0000;
/// `kDNSServiceProtocol_IPv4 | kDNSServiceProtocol_IPv6`.
const PROTOCOL_BOTH: u32 = 0x3;
/// `kDNSServiceErr_NameConflict`.
const ERROR_NAME_CONFLICT: i32 = -65_548;
/// `kDNSServiceErr_Timeout`.
const ERROR_TIMEOUT: i32 = -65_568;
/// The DNS types and class of the address records.
const TYPE_A: u16 = 1;
/// The type of an IPv6 address record.
const TYPE_AAAA: u16 = 28;
/// The class `IN`.
const CLASS_IN: u16 = 1;
/// The lifetime of the address records, in seconds (RFC 6762, section 10).
const RECORD_TTL: u32 = 120;
/// `AF_INET` and `AF_INET6` on macOS.
const FAMILY_INET: u8 = 2;
/// The IPv6 family on macOS.
const FAMILY_INET6: u8 = 30;
/// `POLLIN`.
const POLL_IN: i16 = 1;
/// How long a query or a registration waits for mDNSResponder.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// `struct pollfd`.
#[repr(C)]
struct PollDescriptor {
    descriptor: c_int,
    events: i16,
    returned: i16,
}

/// The reply routine of `DNSServiceRegisterRecord`.
// SAFETY: a routine of this type is called only by mDNSResponder, with the context it was given.
type RegisterRecordReply = unsafe extern "C" fn(ServiceRef, RecordRef, u32, i32, *mut c_void);
/// The reply routine of `DNSServiceGetAddrInfo`.
// SAFETY: a routine of this type is called only by mDNSResponder, with the context it was given.
type AddressReply = unsafe extern "C" fn(ServiceRef, u32, u32, i32, *const c_char, *const u8, u32, *mut c_void);

// SAFETY: the declarations match `dns_sd.h` and `poll.h` of macOS, whose functions are in
// libSystem, which every program of macOS links.
unsafe extern "C" {
    fn DNSServiceCreateConnection(service: *mut ServiceRef) -> i32;
    fn DNSServiceRegisterRecord(
        service: ServiceRef,
        record: *mut RecordRef,
        flags: u32,
        interface: u32,
        fullname: *const c_char,
        record_type: u16,
        record_class: u16,
        length: u16,
        data: *const c_void,
        ttl: u32,
        reply: RegisterRecordReply,
        context: *mut c_void,
    ) -> i32;
    fn DNSServiceGetAddrInfo(
        service: *mut ServiceRef,
        flags: u32,
        interface: u32,
        protocol: u32,
        hostname: *const c_char,
        reply: AddressReply,
        context: *mut c_void,
    ) -> i32;
    fn DNSServiceProcessResult(service: ServiceRef) -> i32;
    fn DNSServiceRefSockFD(service: ServiceRef) -> c_int;
    fn DNSServiceRefDeallocate(service: ServiceRef);
    fn poll(descriptors: *mut PollDescriptor, count: u32, timeout: c_int) -> c_int;
}

/// A failure of mDNSResponder, with its error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DnsServiceError(pub i32);

impl std::fmt::Display for DnsServiceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "DNS-SD error {}", self.0)
    }
}

impl std::error::Error for DnsServiceError {}

/// A connection to mDNSResponder, closed when dropped.
struct Connection(ServiceRef);

// SAFETY: the handle is owned by this value alone; the DNS-SD API may be called from any
// thread as long as calls on one handle do not overlap, which `&mut` and ownership ensure.
unsafe impl Send for Connection {}

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: the handle is valid and deallocated once.
        unsafe { DNSServiceRefDeallocate(self.0) };
    }
}

impl Connection {
    /// Wait for one answer of mDNSResponder and run its reply routine; `false` when none came in
    /// time or the connection failed.
    fn process_one(&self) -> bool {
        // SAFETY: the handle is valid.
        let descriptor = unsafe { DNSServiceRefSockFD(self.0) };
        let mut waiting = PollDescriptor {
            descriptor,
            events: POLL_IN,
            returned: 0,
        };
        let timeout = c_int::try_from(ANSWER_TIMEOUT.as_millis()).unwrap_or(c_int::MAX);
        // SAFETY: one valid descriptor structure, alive during the call.
        let ready = unsafe { poll(&mut waiting, 1, timeout) };
        // SAFETY: the handle is valid and has an answer waiting, so the call does not block.
        ready == 1 && unsafe { DNSServiceProcessResult(self.0) } == 0
    }
}

/// What a query found.
struct QueryState {
    address: Option<IpAddr>,
    finished: bool,
}

// SAFETY: called by `DNSServiceProcessResult` on the thread of `query_address`, with the
// context it gave: a pointer to its `QueryState`, alive during the call.
unsafe extern "C" fn address_found(
    _service: ServiceRef,
    _flags: u32,
    _interface: u32,
    error: i32,
    _hostname: *const c_char,
    address: *const u8,
    _ttl: u32,
    context: *mut c_void,
) {
    // SAFETY: see the comment of the function.
    let state = unsafe { &mut *context.cast::<QueryState>() };
    state.finished = true;
    if error == 0 && !address.is_null() {
        // SAFETY: a non-null address of a reply is a `sockaddr` of its length.
        state.address = unsafe { socket_address(address) };
    }
}

/// The address of a `sockaddr_in` or `sockaddr_in6`.
///
/// # Safety
///
/// `address` points to a `sockaddr` whose first byte is its length.
// SAFETY: the function only reads the `sockaddr` its caller vouches for.
unsafe fn socket_address(address: *const u8) -> Option<IpAddr> {
    // SAFETY: the caller gives a whole `sockaddr` of the length its first byte holds.
    let bytes = unsafe { std::slice::from_raw_parts(address, usize::from(*address)) };
    match bytes.get(1).copied() {
        Some(FAMILY_INET) => <[u8; 4]>::try_from(bytes.get(4..8)?)
            .ok()
            .map(|octets| IpAddr::V4(Ipv4Addr::from(octets))),
        Some(FAMILY_INET6) => <[u8; 16]>::try_from(bytes.get(8..24)?)
            .ok()
            .map(|octets| IpAddr::V6(Ipv6Addr::from(octets))),
        _ => None,
    }
}

/// The first address that answers `host` (such as `office.local`), if one does.
pub fn query_address(host: &str) -> Result<Option<IpAddr>, DnsServiceError> {
    let host = CString::new(host).map_err(|_| DnsServiceError(0))?;
    let mut state = QueryState {
        address: None,
        finished: false,
    };
    let mut handle: ServiceRef = std::ptr::null_mut();
    let context = std::ptr::from_mut(&mut state).cast::<c_void>();
    // SAFETY: the host name and the state live until the connection is closed below, and the
    // reply routine runs only inside `DNSServiceProcessResult` on this thread.
    let status = unsafe {
        DNSServiceGetAddrInfo(
            &mut handle,
            FLAG_TIMEOUT,
            0,
            PROTOCOL_BOTH,
            host.as_ptr(),
            address_found,
            context,
        )
    };
    if status != 0 {
        return Err(DnsServiceError(status));
    }
    let connection = Connection(handle);
    while !state.finished && connection.process_one() {}
    drop(connection);
    Ok(state.address)
}

/// The answer of mDNSResponder to the registration of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// The name was probed and is now this computer's.
    Registered,
    /// Another device answers the name.
    Conflict,
}

/// The answers of mDNSResponder to the records of one registration.
struct RecordAnswers {
    pending: usize,
    conflict: bool,
    error: Option<i32>,
}

// SAFETY: called by `DNSServiceProcessResult` on the thread that holds the registration, with
// the context `register_name` gave: its boxed `RecordAnswers`, alive as long as the connection.
unsafe extern "C" fn record_registered(
    _service: ServiceRef,
    _record: RecordRef,
    _flags: u32,
    error: i32,
    context: *mut c_void,
) {
    // SAFETY: see the comment of the function.
    let answers = unsafe { &mut *context.cast::<RecordAnswers>() };
    answers.pending = answers.pending.saturating_sub(1);
    match error {
        0 => {}
        ERROR_NAME_CONFLICT => answers.conflict = true,
        other => answers.error = Some(other),
    }
}

/// The address records of `host`, kept while this value lives.
pub struct NameRegistration {
    connection: Connection,
    answers: Box<RecordAnswers>,
}

impl std::fmt::Debug for NameRegistration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NameRegistration")
            .field("pending", &self.answers.pending)
            .finish()
    }
}

/// Register the address records of `host` (such as `office.local`) for `addresses`, probed as
/// unique records: mDNSResponder never renames a host record.
pub fn register_name(host: &str, addresses: &[IpAddr]) -> Result<(RegisterOutcome, NameRegistration), DnsServiceError> {
    let fullname = CString::new(host).map_err(|_| DnsServiceError(0))?;
    let mut handle: ServiceRef = std::ptr::null_mut();
    // SAFETY: `handle` receives a new connection.
    let status = unsafe { DNSServiceCreateConnection(&mut handle) };
    if status != 0 {
        return Err(DnsServiceError(status));
    }
    let mut registration = NameRegistration {
        connection: Connection(handle),
        answers: Box::new(RecordAnswers {
            pending: 0,
            conflict: false,
            error: None,
        }),
    };
    for address in addresses {
        registration.add(&fullname, *address)?;
    }
    while registration.answers.pending > 0 && !registration.answers.conflict && registration.connection.process_one() {}
    let answers = &registration.answers;
    match (answers.conflict, answers.error, answers.pending) {
        (true, _, _) => Ok((RegisterOutcome::Conflict, registration)),
        (false, Some(error), _) => Err(DnsServiceError(error)),
        (false, None, 0) => Ok((RegisterOutcome::Registered, registration)),
        (false, None, _) => Err(DnsServiceError(ERROR_TIMEOUT)),
    }
}

impl NameRegistration {
    /// Add the address record of `address` to the connection.
    fn add(&mut self, fullname: &CString, address: IpAddr) -> Result<(), DnsServiceError> {
        let (record_type, data): (u16, Vec<u8>) = match address {
            IpAddr::V4(address) => (TYPE_A, address.octets().to_vec()),
            IpAddr::V6(address) => (TYPE_AAAA, address.octets().to_vec()),
        };
        let length = u16::try_from(data.len()).map_err(|_| DnsServiceError(0))?;
        let context = std::ptr::from_mut(self.answers.as_mut()).cast::<c_void>();
        let mut record: RecordRef = std::ptr::null_mut();
        // SAFETY: the name and the data live until the call returns (the record is copied); the
        // context is the boxed answers, which live as long as the connection.
        let status = unsafe {
            DNSServiceRegisterRecord(
                self.connection.0,
                &mut record,
                FLAG_UNIQUE,
                0,
                fullname.as_ptr(),
                record_type,
                CLASS_IN,
                length,
                data.as_ptr().cast::<c_void>(),
                RECORD_TTL,
                record_registered,
                context,
            )
        };
        if status != 0 {
            return Err(DnsServiceError(status));
        }
        self.answers.pending += 1;
        Ok(())
    }
}
