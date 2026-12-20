//! Version ranges (DLV-5.7): one or more comparators separated by a comma and a space, each an
//! operator followed by a full version.

/// A full version of a comparator: `MAJOR.MINOR.PATCH`, numbers without leading zeros, as
/// Semantic Versioning 2.0 writes them; no pre-release and no build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReleaseVersion {
    major: u64,
    minor: u64,
    patch: u64,
}

impl ReleaseVersion {
    /// The version of this text, or `None` when it is not a full version.
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(number);
        let version = Self {
            major: numbers.next()??,
            minor: numbers.next()??,
            patch: numbers.next()??,
        };
        numbers.next().is_none().then_some(version)
    }

    /// The major, minor and patch numbers.
    pub fn numbers(self) -> (u64, u64, u64) {
        (self.major, self.minor, self.patch)
    }
}

fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let leading_zero = text.len() > 1 && text.starts_with('0');
    (digits && !leading_zero).then(|| text.parse().ok()).flatten()
}

/// The operator of a comparator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operator {
    /// `=`.
    Equal,
    /// `>=`.
    GreaterOrEqual,
    /// `<=`.
    LessOrEqual,
    /// `>`.
    Greater,
    /// `<`.
    Less,
}

impl Operator {
    /// Longer operators first, so that `>=` is not read as `>`.
    const ALL: [(Self, &'static str); 5] = [
        (Self::GreaterOrEqual, ">="),
        (Self::LessOrEqual, "<="),
        (Self::Equal, "="),
        (Self::Greater, ">"),
        (Self::Less, "<"),
    ];
}

/// One comparator: an operator and a full version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Comparator {
    operator: Operator,
    version: ReleaseVersion,
}

impl Comparator {
    fn parse(text: &str) -> Option<Self> {
        Operator::ALL.into_iter().find_map(|(operator, symbol)| {
            let version = ReleaseVersion::parse(text.strip_prefix(symbol)?)?;
            Some(Self { operator, version })
        })
    }

    /// The operator.
    pub fn operator(self) -> Operator {
        self.operator
    }

    /// The version.
    pub fn version(self) -> ReleaseVersion {
        self.version
    }

    /// Whether a version meets the comparator.
    pub fn matches(self, version: ReleaseVersion) -> bool {
        match self.operator {
            Operator::Equal => version == self.version,
            Operator::GreaterOrEqual => version >= self.version,
            Operator::LessOrEqual => version <= self.version,
            Operator::Greater => version > self.version,
            Operator::Less => version < self.version,
        }
    }
}

/// A version range of DLV-5.7, for example `>=1.5.0, <2.0.0`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VersionRange {
    text: String,
    comparators: Vec<Comparator>,
}

impl VersionRange {
    /// The range of this text, or `None` when it is not a range of DLV-5.7.
    pub fn parse(text: &str) -> Option<Self> {
        let comparators = text.split(", ").map(Comparator::parse).collect::<Option<Vec<_>>>()?;
        Some(Self {
            text: text.to_owned(),
            comparators,
        })
    }

    /// The comparators, in the order of the text.
    pub fn comparators(&self) -> &[Comparator] {
        &self.comparators
    }

    /// Whether a version meets every comparator.
    pub fn matches(&self, version: ReleaseVersion) -> bool {
        self.comparators.iter().all(|comparator| comparator.matches(version))
    }

    /// The range as the sheet writes it.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}
