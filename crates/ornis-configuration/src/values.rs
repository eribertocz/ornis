//! The values that are one of a few words, or a name.

/// Declares a type whose values are the words of a key.
macro_rules! words {
    ($(#[$documentation:meta])* $kind:ident { $($(#[$meaning:meta])* $name:ident = $word:literal,)* }) => {
        $(#[$documentation])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($(#[$meaning])* $name,)*
        }

        impl $kind {
            /// Every word, in the order of CFG-2.
            pub(crate) const WORDS: &'static [&'static str] = &[$($word),*];

            /// The value of the word `text`.
            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($word => Some(Self::$name),)*
                    _ => None,
                }
            }

            /// The word of the value.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$name => $word,)*
                }
            }
        }
    };
}

words! {
    /// Which devices use the installation (NET-1.2).
    Devices {
        /// Only this computer.
        ThisComputer = "this_computer",
        /// Other devices too.
        OtherDevices = "other_devices",
    }
}

words! {
    /// Where the address and its certificate come from (NET-1.2).
    AddressKind {
        /// A `.local` name and the local authority.
        Internal = "internal",
        /// A name under the domain of the customer, and a public authority.
        Domain = "domain",
        /// The name and the certificate of the company.
        CompanyCertificate = "company_certificate",
    }
}

words! {
    /// Who holds the identities (IDP-1).
    IdentityPath {
        /// The bundled provider.
        Bundled = "bundled",
        /// The provider of the company.
        Company = "company",
        /// A bridge to it.
        Bridge = "bridge",
    }
}

words! {
    /// How the connection to the mail server is secured (ACS-6.2). There is no other way.
    MailSecurity {
        /// TLS from the first byte.
        Tls = "tls",
        /// TLS that SMTP asks for first; a server that does not offer it receives nothing.
        StartTls = "starttls",
    }
}

words! {
    /// How the updates of the DNS server are signed (NET-3.2).
    DnsKeyAlgorithm {
        /// HMAC with SHA-256.
        HmacSha256 = "hmac-sha256",
        /// HMAC with SHA-512.
        HmacSha512 = "hmac-sha512",
    }
}

words! {
    /// The outside copy of the seals (BKP-4).
    OutsideCopy {
        /// A folder.
        Folder = "folder",
        /// Two time-stamping services.
        Timestamp = "timestamp",
        /// The administrator does not want one.
        NotWanted = "not_wanted",
    }
}

/// The name of the installation (NET-2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallationName(String);

impl InstallationName {
    /// The name `text`: 3 to 40 lower-case letters, digits and hyphens, a letter or a digit at
    /// both ends.
    pub fn parse(text: &str) -> Option<Self> {
        let ends = !text.starts_with('-') && !text.ends_with('-');
        ((3..=40).contains(&text.len()) && ends && is_identifier(text)).then(|| Self(text.to_owned()))
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `text` is one or more lower-case letters, digits and hyphens.
pub(crate) fn is_identifier(text: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    !text.is_empty() && text.bytes().all(allowed)
}
