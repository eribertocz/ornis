# Recorded answers of real time-stamping services

They are data of the tests of `github.com/digitorus/timestamp` at `v0.0.0-20231217203849-220c5c2851b7`, whose content
`tools/ornis-sigstore/go.sum` pins, under its licence, BSD 2-Clause (Copyright (c) 2017, Digitorus B.V.). Its file
`timestamp_test.go` writes them as bytes. No test calls a service.

| File | What it is |
|---|---|
| `nonce.tsq`, `nonce.tsr` | A question with a nonce and its answer, of a service of GlobalSign, 2017-04-19 |
| `without-nonce.tsr` | An answer of the same service to a question without a nonce |
| `without-certificates.tsq`, `without-certificates.tsr` | A question that asks for no certificates, and its answer |
| `rejected.tsr` | An answer that the service did not grant |
| `public-root.tst` | A token of another service of GlobalSign, 2017-02-01 |
| `issuer.der` | The certificate that issued the one of `nonce.tsr`, as that answer brings it |
| `globalsign-root-r3.der` | GlobalSign Root CA - R3, which every system trusts and `public-root.tst` reaches |
