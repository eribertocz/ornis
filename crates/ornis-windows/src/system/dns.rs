//! Multicast DNS through the DNS client of Windows: a query, and the registration of a service
//! with its host name (`DnsQueryEx`, `DnsServiceRegister`).

use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;
use windows_sys::Win32::Foundation::{DNS_ERROR_RCODE_NAME_ERROR, DNS_INFO_NO_RECORDS, DNS_REQUEST_PENDING};
use windows_sys::Win32::NetworkManagement::Dns::{
    DNS_QUERY_MULTICAST_ONLY, DNS_QUERY_REQUEST, DNS_QUERY_REQUEST_VERSION1, DNS_QUERY_RESULT, DNS_RECORDA,
    DNS_SERVICE_CANCEL, DNS_SERVICE_INSTANCE, DNS_SERVICE_REGISTER_REQUEST, DNS_TYPE_A, DNS_TYPE_AAAA, DnsFree,
    DnsFreeRecordList, DnsQueryEx, DnsServiceConstructInstance, DnsServiceDeRegister, DnsServiceFreeInstance,
    DnsServiceRegister, IP6_ADDRESS,
};

/// The status `ERROR_TIMEOUT` of a multicast query no device answered.
const ERROR_TIMEOUT_STATUS: i32 = 1460;

/// How long a registration or its removal waits for the DNS client to answer.
const COMPLETION_TIMEOUT: Duration = Duration::from_secs(10);

/// A failure of the DNS client, with its status code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DnsError(pub i64);

impl std::fmt::Display for DnsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "DNS status {}", self.0)
    }
}

impl std::error::Error for DnsError {}

/// The text as a wide string with its final zero.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The first address that answers `host` (such as `office.local`) by multicast DNS only, if one
/// does.
pub fn query_multicast_address(host: &str) -> Result<Option<IpAddr>, DnsError> {
    let name = wide(host);
    let mut first = None;
    for record_type in [DNS_TYPE_A, DNS_TYPE_AAAA] {
        let request = DNS_QUERY_REQUEST {
            Version: DNS_QUERY_REQUEST_VERSION1,
            QueryName: name.as_ptr(),
            QueryType: record_type,
            QueryOptions: u64::from(DNS_QUERY_MULTICAST_ONLY),
            ..Default::default()
        };
        let mut result = DNS_QUERY_RESULT {
            Version: DNS_QUERY_REQUEST_VERSION1,
            ..Default::default()
        };
        // SAFETY: `request` and the name it points to live until the call returns; without a
        // completion routine the call is synchronous and writes only into `result`.
        let status = unsafe { DnsQueryEx(&request, &mut result, std::ptr::null_mut()) };
        match status {
            0 => {
                let found = first_address(result.pQueryRecords);
                // SAFETY: the records were allocated by `DnsQueryEx` and are not used again.
                unsafe { DnsFree(result.pQueryRecords.cast::<c_void>(), DnsFreeRecordList) };
                first = first.or(found);
            }
            // A multicast query that nobody answers ends when its time runs out.
            DNS_INFO_NO_RECORDS | ERROR_TIMEOUT_STATUS => {}
            status if status == DNS_ERROR_RCODE_NAME_ERROR as i32 => {}
            status => return Err(DnsError(i64::from(status))),
        }
    }
    Ok(first)
}

/// The first address record of a list of records.
fn first_address(mut record: *const DNS_RECORDA) -> Option<IpAddr> {
    while !record.is_null() {
        // SAFETY: `record` is a non-null element of the list `DnsQueryEx` returned, still
        // allocated; the union is read in the variant its `wType` names.
        let (record_type, address, next) = unsafe {
            let current = &*record;
            let address = match current.wType {
                DNS_TYPE_A => Some(IpAddr::V4(Ipv4Addr::from(current.Data.A.IpAddress.to_ne_bytes()))),
                DNS_TYPE_AAAA => Some(IpAddr::V6(Ipv6Addr::from(current.Data.AAAA.Ip6Address.IP6Byte))),
                _ => None,
            };
            (current.wType, address, current.pNext.cast_const())
        };
        if matches!(record_type, DNS_TYPE_A | DNS_TYPE_AAAA) && address.is_some() {
            return address;
        }
        record = next;
    }
    None
}

/// Where a completion routine sends the status it receives.
struct Completion {
    sender: SyncSender<u32>,
}

// SAFETY: called by the DNS client once per request, with the context `wait_for` gave: a
// pointer from `Arc::into_raw` that this routine takes back exactly once. The instance it
// receives is not touched: the registration keeps and frees its own.
unsafe extern "system" fn completed(status: u32, context: *const c_void, _instance: *const DNS_SERVICE_INSTANCE) {
    // SAFETY: see the comment of the function: the pointer comes from `Arc::into_raw`.
    let completion = unsafe { Arc::from_raw(context.cast::<Completion>()) };
    let _sent = completion.sender.try_send(status);
}

/// Run `start` with a register request whose completion routine reports to this thread, and
/// wait for its status.
fn wait_for(
    instance: *mut DNS_SERVICE_INSTANCE,
    start: impl FnOnce(&DNS_SERVICE_REGISTER_REQUEST) -> u32,
) -> Result<(), DnsError> {
    let (sender, receiver) = sync_channel(1);
    let context = Arc::into_raw(Arc::new(Completion { sender }));
    let request = DNS_SERVICE_REGISTER_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1,
        InterfaceIndex: 0,
        pServiceInstance: instance,
        pRegisterCompletionCallback: Some(completed),
        pQueryContext: context.cast_mut().cast::<c_void>(),
        hCredentials: std::ptr::null_mut(),
        unicastEnabled: 0,
    };
    let status = start(&request);
    if status != DNS_REQUEST_PENDING as u32 {
        // SAFETY: the request was refused, so the routine never runs and never takes the context.
        drop(unsafe { Arc::from_raw(context) });
        return Err(DnsError(i64::from(status)));
    }
    match receiver.recv_timeout(COMPLETION_TIMEOUT) {
        Ok(0) => Ok(()),
        Ok(status) => Err(DnsError(i64::from(status))),
        Err(_) => Err(DnsError(i64::from(DNS_REQUEST_PENDING))),
    }
}

/// A service registered with the DNS client: dropping it removes the service and its host name.
#[derive(Debug)]
pub struct ServiceRegistration {
    instance: *mut DNS_SERVICE_INSTANCE,
}

// SAFETY: the instance is owned by this value alone and is only passed to the DNS API, which
// may be called from any thread.
unsafe impl Send for ServiceRegistration {}

/// Register the service `instance` (such as `office._https._tcp.local`) on `port`, with the
/// host name `host` (such as `office.local`) for `ipv4` and `ipv6`.
pub fn register_service(
    instance: &str,
    host: &str,
    ipv4: Option<Ipv4Addr>,
    ipv6: Option<Ipv6Addr>,
    port: u16,
) -> Result<ServiceRegistration, DnsError> {
    let service = wide(instance);
    let host = wide(host);
    let ipv4 = ipv4.map(|address| u32::from_ne_bytes(address.octets()));
    let ipv6 = ipv6.map(|address| IP6_ADDRESS {
        IP6Byte: address.octets(),
    });
    let ipv4_pointer = ipv4.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    let ipv6_pointer = ipv6.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: every pointer lives until the call returns; the function copies what it needs
    // into the instance it allocates.
    let instance = unsafe {
        DnsServiceConstructInstance(
            service.as_ptr(),
            host.as_ptr(),
            ipv4_pointer,
            ipv6_pointer,
            port,
            0,
            0,
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if instance.is_null() {
        return Err(DnsError(0));
    }
    let registration = ServiceRegistration { instance };
    let mut cancel = DNS_SERVICE_CANCEL::default();
    // SAFETY: the request and its instance live until the call returns; the instance lives in
    // `registration` until it is removed.
    wait_for(instance, |request| unsafe { DnsServiceRegister(request, &mut cancel) })?;
    Ok(registration)
}

impl Drop for ServiceRegistration {
    fn drop(&mut self) {
        // SAFETY: the instance was registered and is still allocated; it is freed only after the
        // removal answered or failed.
        let _removed = wait_for(self.instance, |request| unsafe {
            DnsServiceDeRegister(request, std::ptr::null_mut())
        });
        // SAFETY: the instance came from `DnsServiceConstructInstance` and is freed once.
        unsafe { DnsServiceFreeInstance(self.instance) };
    }
}
