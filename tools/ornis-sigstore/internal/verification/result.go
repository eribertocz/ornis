package verification

// Result is the outcome of the verification of one bundle (TEC-5.3).
type Result string

const (
	// Verified: the bundle verifies, its statement is the file and its signer is the one
	// expected.
	Verified Result = "verified"
	// SignatureInvalid: the bundle does not verify, or its statement is not the file
	// (DLV-4.2, DLV-14.10).
	SignatureInvalid Result = "signature_invalid"
	// SignerUnexpected: the bundle verifies but its issuer or subject is not the one
	// expected (DLV-14.12).
	SignerUnexpected Result = "signer_unexpected"
)

// Extensions are the certificate extensions of the signer that DLV-14.12 names, as the
// certificate holds them.
type Extensions struct {
	// BuildTrigger is the event that started the workflow (OID 1.3.6.1.4.1.57264.1.20).
	BuildTrigger string `json:"build_trigger"`
	// RunnerEnvironment is the kind of runner (OID 1.3.6.1.4.1.57264.1.11).
	RunnerEnvironment string `json:"runner_environment"`
	// SourceRepositoryIdentifier is the numeric identifier of the repository
	// (OID 1.3.6.1.4.1.57264.1.15).
	SourceRepositoryIdentifier string `json:"source_repository_identifier"`
	// SourceRepositoryOwnerIdentifier is the numeric identifier of its owner
	// (OID 1.3.6.1.4.1.57264.1.17).
	SourceRepositoryOwnerIdentifier string `json:"source_repository_owner_identifier"`
	// SourceRepositoryRef is the reference the workflow ran for (OID 1.3.6.1.4.1.57264.1.14).
	SourceRepositoryRef string `json:"source_repository_ref"`
}

// Outcome is the result of one verification and, when verified, the extensions of the
// signer.
type Outcome struct {
	// Result is the outcome.
	Result Result `json:"result"`
	// Extensions is present only when the result is Verified.
	Extensions *Extensions `json:"extensions,omitempty"`
}

// rejected is the outcome of a bundle that does not verify or whose signer is not expected.
func rejected(result Result) Outcome {
	return Outcome{Result: result}
}
