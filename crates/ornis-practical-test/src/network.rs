//! The category of the network of Windows (PRT-2.12), which the program reads and never changes.

use std::net::IpAddr;

/// The category of a network of Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkCategory {
    /// A public network.
    Public,
    /// A private network, the only one the rules of PRT-2.10 are for.
    Private,
    /// The network of a domain.
    Domain,
}

/// What reads the category of the network of the interface that has an address, none when it
/// cannot be read or the system has none.
pub type ReadCategory = Box<dyn Fn(IpAddr) -> Option<NetworkCategory>>;

/// The script that writes the category of the network of the interface that has `address`, as the
/// number of `MSFT_NetConnectionProfile`, which no language changes. It uses only classes of .NET,
/// so that no module found on the search path of PowerShell takes the place of the system's. It
/// writes one number, as Windows can list one address more than once.
pub fn category_script(address: IpAddr) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'
$scope = 'root\\StandardCimv2'
$found = 'SELECT InterfaceIndex FROM MSFT_NetIPAddress WHERE IPAddress = ''{address}'''
foreach ($interface in [System.Management.ManagementObjectSearcher]::new($scope, $found).Get()) {{
  $profiles = 'SELECT NetworkCategory FROM MSFT_NetConnectionProfile WHERE InterfaceIndex = ' + $interface['InterfaceIndex']
  foreach ($profile in [System.Management.ManagementObjectSearcher]::new($scope, $profiles).Get()) {{
    [Console]::Out.WriteLine([int]$profile['NetworkCategory'])
    exit
  }}
}}"
    )
}

/// The category the script wrote: exactly one number of `MSFT_NetConnectionProfile`.
pub fn parse_category(written: &[u8]) -> Option<NetworkCategory> {
    match written.trim_ascii() {
        b"0" => Some(NetworkCategory::Public),
        b"1" => Some(NetworkCategory::Private),
        b"2" => Some(NetworkCategory::Domain),
        _ => None,
    }
}

/// The category of the network of the interface that has `address` on this system; none outside
/// Windows, and none when it cannot be read.
pub fn system_network_category(address: IpAddr) -> Option<NetworkCategory> {
    #[cfg(windows)]
    {
        let program = crate::system_programs::system_program(crate::system_programs::POWERSHELL)?;
        let ran = std::process::Command::new(program)
            .args(["-NoProfile", "-NonInteractive", "-Command", &category_script(address)])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        ran.status.success().then(|| parse_category(&ran.stdout)).flatten()
    }
    #[cfg(not(windows))]
    {
        let _unused = address;
        None
    }
}
