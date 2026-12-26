# Delivery contract C6: the release sheet

## Purpose

The release sheet is the one machine-readable description of a release: which module and
version it is, which C6 version it meets, which files and programs it has, how `ornis` runs,
checks, backs up and upgrades it, which versions of the other modules and contracts it accepts,
and what it needs to run. `ornis` reads only this sheet to install a module: it holds no
knowledge of a module that the sheet could hold.

## Depends on

[`contract.md`](contract.md), [`runtime.md`](runtime.md),
[`../contracts/schemas/release-sheet-1.schema.json`](../contracts/schemas/release-sheet-1.schema.json),
[`../contracts/examples/release-sheet-1/`](../contracts/examples/release-sheet-1/).

## DLV-5 The release sheet

- **DLV-5.1.** The release sheet is the file `<module>-<version>-release.json`: one JSON object,
  UTF-8 without a byte order mark, valid against the schema of its major version
  (`contracts/schemas/release-sheet-1.schema.json` for C6 1.x).
- **DLV-5.2.** The sheet MUST NOT have a field that the C6 version it declares does not define.
  The delivery check rejects an unknown field (`ORN_DLV_SHEET_INVALID`).
- **DLV-5.3.** `module`, `version`, the file names and the tag of the signature MUST agree: the
  same module and the same version everywhere (`ORN_DLV_VERSION_MISMATCH`).
- **DLV-5.4.** Every archive, bill of materials and image of DLV-3.2 and DLV-3.3 is listed once
  in `files`, with the same SHA-256 as in the checksums file. The sheet does not list itself, the
  checksums file or the `.sigstore.json` files: the checksums file lists the sheet (DLV-4.1), so
  neither depends on the other's hash. A listed file that is missing is `ORN_DLV_FILE_MISSING`; a file with a reserved
  name that is not listed is `ORN_DLV_FILE_UNLISTED`.
- **DLV-5.5.** Every program in `programs` is present in every archive, with `.exe` on Windows
  (`ORN_DLV_PROGRAM_MISSING`). Exactly one program has the role `main`.
- **DLV-5.6.** In `commands`, each command is the list of arguments passed to the main program,
  without the program itself. The only placeholders are `{configuration}` (the path of the
  configuration file), `{destination}` and `{source}` (a directory for backup and restore), each
  written as a whole argument; from C6 1.2, `{file}` too (DLV-7.10), once in each order that
  takes persons and in no other command; from C6 1.3, `{archive}` and `{key_file}` (DLV-10.11), each once in the two
  commands of that rule and in no other. `ornis` never builds a command line of a module in any other way.
- **DLV-5.7.** A version range is one or more comparators separated by a comma and a space.
  Each comparator is an operator (`=`, `>=`, `<=`, `>` or `<`) followed by a full version, for
  example `">=1.5.0, <2.0.0"`. No other form is accepted.
- **DLV-5.8.** `accepts` lists every other module this release talks to when installed, with the
  range of its versions this release works with and, for each contract of that module it reads,
  the range of the contract's versions. A module that is embedded as a library (Menura inside
  Accipiter) is not listed: it is part of the release.

## Fields

| Field | Type | Required | Meaning | Rule |
|---|---|---|---|---|
| `delivery_contract` | string `MAJOR.MINOR` | Yes | The C6 version this release meets | DLV-1.5 |
| `module` | `mergus`, `menura`, `accipiter`, `ceyx`, `nucifraga`, or `ornis` for its own release | Yes | The module | CNV-3.3, DLV-14.16 |
| `version` | string, Semantic Versioning 2.0 | Yes | The release version, without `v` | DLV-3.1 |
| `kind` | `service` or `tool` | Yes | The kind of delivery | DLV-1.7 |
| `source.repository` | string, URL | Yes | `https://github.com/<owner>/<module>` | DLV-4.3 |
| `source.tag` | string | Yes | `v<version>` | DLV-4.2 |
| `source.commit` | string, 40 lower-case hexadecimal digits | Yes | The commit of the tag | DLV-4.2 |
| `source.release_workflow` | string | Yes | Path of the workflow that signs, for example `.github/workflows/release.yml` | DLV-4.3 |
| `platforms` | list of platform identifiers | Yes | The platforms with an archive | DLV-2.1 |
| `files[]` | list of objects | Yes | The release files of DLV-5.4 | DLV-5.4 |
| `files[].name` | string | Yes | The file name | DLV-3.2 |
| `files[].role` | `archive`, `bill_of_materials`, `image` | Yes | What the file is | DLV-3.2 |
| `files[].platform` | platform identifier | Yes | The platform of the file | DLV-3.2 |
| `files[].sha256` | string, 64 lower-case hexadecimal digits | Yes | Its SHA-256 | DLV-4.1 |
| `files[].size` | integer, bytes | Yes | Its size | DLV-5.4 |
| `files[].image_digest` | `sha256:` and 64 hexadecimal digits | For `image` | The digest of the image manifest | DLV-2.5 |
| `files[].program_path` | absolute path | For `image` | Where the main program is inside the image | DLV-2.5 |
| `files[].user` | `<uid>:<gid>` | For `image` | The user the image runs as; never `0` | DLV-2.5 |
| `programs[]` | list of objects | Yes | The programs of every archive | DLV-5.5 |
| `programs[].name` | string | Yes | `<module>` or `<module>-<suffix>`, without `.exe` | DLV-3.6 |
| `programs[].role` | `main`, `helper`, `mcp` | Yes | `main`: the one `ornis` runs; `helper`: started by the main program; `mcp`: a local MCP server | DLV-5.5 |
| `commands.start` | list of strings | `service`: yes; `tool`: no | Starts the service in the foreground | DLV-7.1 |
| `commands.check_configuration` | list of strings | If `configuration` is not `null` | Checks the configuration without starting | DLV-6.5 |
| `commands.version` | list of strings | Yes | Prints the version and ends | DLV-7.7 |
| `commands.backup`, `commands.restore` | list of strings | If `backup.method` is `commands` | Backs up to `{destination}`; restores from `{source}` | DLV-10.2 |
| `commands.migrate` | list of strings | If `upgrade.migration` is `command` | Migrates the state written by an earlier version | DLV-11.2 |
| `commands.probe` | list of strings | `service`: yes | Ends with 0 when `/readyz` answers 200, otherwise 1; usable as a container health check | DLV-8.4 |
| `commands.verify_backup` | list of strings | If `backup.method` is not `none` | Checks a backup at `{source}` without starting, without network and without touching the running state; 0 when good | DLV-10.6 |
| `commands.end_sessions`, `.remove_persons` | list of strings with `{file}` | No; from C6 1.2, `service` only | Orders about persons to the running service | DLV-7.9 |
| `commands.apply_aliases`, `.undo_aliases` | list of strings with `{file}` | No; from C6 1.2, `service` only, both or none | The change of identity of persons, and its undo | DLV-7.9 |
| `commands.count_private_loss` | list of strings | No; from C6 1.2, `service` only | How many persons a change of provider would cost their private content | DLV-7.9 |
| `commands.first_administrator_link` | list of strings | No; from C6 1.2, `service` only | The link of the first administrator of the module | DLV-7.9 |
| `commands.describe_import`, `.import` | list of strings with `{archive}` and `{key_file}` | No; from C6 1.3, both or none | What a file made by the module alone brings, without changing anything; bringing it to a module without state | DLV-10.11 |
| `commands.serve` | list of strings | `tool`: optional | A long-running mode of a tool, supervised by `ornis` like a service | DLV-1.7 |
| `configuration` | object or `null` | Yes | `null` when the module has no configuration file | DLV-6 |
| `configuration.format` | `toml` | Yes | The file format | DLV-6.1 |
| `configuration.reference` | string, URL | Yes | Where the published description of every key lives | DLV-6.2 |
| `configuration.schema` | string or `null` | Yes | Path in the archive of a JSON Schema of the file, or `null` | DLV-6.2 |
| `configuration.bindings` | object | Yes | The dotted keys `ornis` writes; each `null` when the module has no such key | DLV-6.6 |
| `configuration.bindings.listen_address`, `.listen_port` | key or `null` | Yes | Where the service listens | DLV-6.6 |
| `configuration.bindings.tls_certificate`, `.tls_key` | key or `null` | Yes | The certificate and key files the service serves with | DLV-6.6 |
| `configuration.bindings.tls_trust_bundle` | key or `null` | Yes | A file of extra authorities the module trusts for its outbound HTTPS | DLV-6.6 |
| `configuration.bindings.tls_reload` | `signal`, `restart`, `none` | Yes | How the module takes a renewed certificate: on `SIGHUP` (Windows: a restart), only on restart, or never applies | DLV-6.6 |
| `configuration.bindings.public_url` | key or `null` | Yes | The address persons and modules use to reach the service | DLV-6.7 |
| `configuration.bindings.issuers` | key or `null` | Yes | The array of DLV-12.2 | DLV-6.6 |
| `configuration.bindings.issuer_keys` | object or `null` | Yes | `client_id`, `client_secret`, `groups_claim`, `scope_ceiling`: keys inside each issuer entry, each a key or `null` | DLV-6.7 |
| `configuration.bindings.issuer_keys.scope_claim` | key or `null` | No; from C6 1.1 | The key with the name of the claim that carries the scopes | DLV-6.8 |
| `configuration.bindings.peer_places[]` | list of `{module, place, key}` | No; from C6 1.1 | Places of another module that this one reads | DLV-6.8 |
| `configuration.bindings.loopback_http` | boolean | No; from C6 1.1 | Whether it accepts `http://localhost` while it listens on loopback | DLV-6.8 |
| `configuration.bindings.issuer_keys.machine_client_id`, `.machine_client_secret` | key | No; from C6 1.2, both or none | The client for work without a person | DLV-6.9 |
| `configuration.bindings.issuer_keys.change_client_id`, `.change_client_secret` | key | No; from C6 1.2, both or none | The client that changes something for a person | DLV-6.9 |
| `configuration.bindings.issuer_keys.machine_clients`, `.agent_clients` | key | No; from C6 1.2 | The lists of callers without a person and of agents | DLV-6.9 |
| `configuration.bindings.outside_place` | key | No; from C6 1.2 | The folder of the outside copy | DLV-6.9 |
| `configuration.bindings.network_proxy` | key | No; from C6 1.2 | The proxy for what leaves the installation | DLV-6.9 |
| `configuration.bindings.chosen_addresses` | boolean | No; from C6 1.2 | Whether it connects to outside addresses that an administrator chooses | DLV-6.9 |
| `configuration.bindings.own_secrets` | key | No; from C6 1.3 | The folder of the secrets that a person enters in the module | DLV-6.10 |
| `configuration.bindings.role_mapping` | `{key, roles[]}` or `null` | Yes | Where the mapping group → role is written, and the roles the module publishes | DLV-6.7 |
| `configuration.bindings.generated_secrets[]` | list of `{key, bytes}` | Yes; may be empty | Secrets generated once at installation, 16 to 64 bytes | DLV-6.7 |
| `configuration.bindings.peers` | object, module name → key | Yes; may be empty | Where the address of each other module is written | DLV-6.7 |
| `configuration.bindings.language` | key or `null` | Yes | The language of texts for persons | DLV-6.6 |
| `configuration.bindings.secret_reference` | `file_table` | Yes | Secrets are written as `{ file = "<path>" }` | DLV-6.4 |
| `stop_seconds` | integer, 1 to 300 | `service`: yes | The longest a clean stop takes | DLV-7.3 |
| `exit_codes[]` | list of `{code, meaning}` | Yes | Every exit code the main program uses | DLV-7.6 |
| `state[]` | list of objects | Yes; may be empty | Every place the module writes | DLV-9.1 |
| `state[].name` | string | Yes | A name unique in the sheet | DLV-9.1 |
| `state[].places` | list of `directory`, `object_store` | Yes | The kinds of place the key accepts; `directory` is always among them | DLV-9.1, DLV-9.4 |
| `state[].role` | `durable`, `cache`, `temporary` | Yes | Whether losing it loses something | DLV-9.3 |
| `state[].configuration_key` | string or `null` | Yes | The configuration key that sets the place, in dotted form; `null` for the directory that holds `{configuration}` (DLV-9.6) | DLV-9.1, DLV-9.6 |
| `backup.method` | `none`, `commands`, `stopped_copy` | Yes | How the durable state is backed up | DLV-10.1 |
| `backup.while` | `running`, `stopped`, `both` | No; from C6 1.1, only with the method `commands` | The state of the service in which `commands.backup` works; without it, `stopped` | DLV-10.8 |
| `backup.signature_path` | string, a path of letters, digits, `-`, `_` and `/` | No; from C6 1.2, `service` only, not with the method `none` | The page where an administrator signs that a service put back may go on; without it, the service does not wait for a signature | DLV-10.9 |
| `upgrade.reads_state_from` | version range | Yes | The earlier versions whose state this release reads | DLV-11.1 |
| `upgrade.migration` | `none`, `automatic`, `command` | Yes | How that state is migrated | DLV-11.2 |
| `upgrade.downgrade` | `supported`, `restore_only` | Yes | Whether the previous version reads the state this one writes | DLV-11.3 |
| `upgrade.configuration_changes[]` | list of `{key, change, replacement}` | Yes; may be empty | Every key of the previous minor version that is renamed or removed | DLV-11.4 |
| `accepts[]` | list of objects | Yes; may be empty | DLV-5.8 | DLV-5.8 |
| `accepts[].module` | module name | Yes | The other module | DLV-5.8 |
| `accepts[].versions` | version range | Yes | Its versions this release works with | DLV-5.8 |
| `accepts[].contracts[]` | list of `{name, versions}` | Yes; may be empty | The contracts of that module this release reads, by their own names | DLV-5.8 |
| `provides[]` | list of `{name, version}` | Yes; may be empty | The contracts this release publishes, by their own names | DLV-5.8 |
| `resources.memory_mib` | integer | Yes | Minimum memory for the smallest installation | DLV-5.9 |
| `resources.disk_mib` | integer | Yes | Minimum free disk, state included, for the smallest installation | DLV-5.9 |
| `identity` | object or `null` | Yes | `null` when the module serves no person | DLV-12 |
| `identity.several_issuers` | boolean | Yes | Whether the module accepts more than one entry in `identity.issuers` | DLV-12.4 |
| `advisories` | string, URL | Yes | Where the module publishes its security advisories | DLV-13.1 |
| `fixes_advisories[]` | list of strings | Yes; may be empty | The advisory identifiers this release fixes | DLV-13.3 |

- **DLV-5.9.** `resources` states the minimum for the smallest installation: one person, the
  module's own example data. It is a floor for the installer's warning, not a promise of
  performance.

## Test cases

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | Each example of `contracts/examples/release-sheet-1/` | Valid against the schema | DLV-5.1 |
| 2 | A sheet with a field `homepage` | `ORN_DLV_SHEET_INVALID` naming `/homepage` | DLV-5.2 |
| 3 | A sheet with `version` `0.8.0` in the files of `0.8.1` | `ORN_DLV_VERSION_MISMATCH` | DLV-5.3 |
| 4 | An archive listed with a SHA-256 other than its checksums line | `ORN_DLV_CHECKSUM_MISMATCH` | DLV-5.4 |
| 5 | A `.cdx.json` release file absent from `files` | `ORN_DLV_FILE_UNLISTED` | DLV-5.4 |
| 6 | `programs` names `menura-mcp`, absent from the Windows archive | `ORN_DLV_PROGRAM_MISSING` naming the platform | DLV-5.5 |
| 7 | Two programs with the role `main` | `ORN_DLV_SHEET_INVALID` | DLV-5.5 |
| 8 | `commands.start` = `["serve", "--config={configuration}"]` | `ORN_DLV_SHEET_INVALID`: a placeholder is not a whole argument | DLV-5.6 |
| 9 | A `service` without `commands.start` or without `stop_seconds` | `ORN_DLV_SHEET_INVALID` | DLV-5.1 |
| 10 | `accepts[].versions` = `"1.5"` | `ORN_DLV_SHEET_INVALID`: not a range of DLV-5.7 | DLV-5.7 |
| 11 | `backup.method` = `commands` without `commands.backup` | `ORN_DLV_SHEET_INVALID` | DLV-5.1 |
| 12 | A generated secret of 8 bytes | `ORN_DLV_SHEET_INVALID` | DLV-6.7 |
| 13 | `stop_seconds` = 301 | `ORN_DLV_SHEET_INVALID` | DLV-7.3 |
| 14 | Two places with `configuration_key` = `null`, or one with `places` = `["directory", "object_store"]` | `ORN_DLV_SHEET_INVALID` | DLV-9.6 |
| 14b | A sheet of C6 `1.1` without the fields of DLV-6.8 and DLV-10.8, and with the four | Valid | DLV-5.2 |
| 14c | A sheet of C6 `1.0` with `peer_places` | `ORN_DLV_SHEET_INVALID` | DLV-5.2 |
| 14d | `peer_places` that names the module of the sheet | `ORN_DLV_SHEET_INVALID` | DLV-6.8 |
| 14e | A sheet of C6 `1.0` with `backup.while`; one of `1.1` with it and the method `stopped_copy` or `none` | `ORN_DLV_SHEET_INVALID` | DLV-10.8 |
| 14f | A sheet of C6 `1.2` without the fields of DLV-6.9, DLV-7.9 and DLV-10.9, and with all of them; the examples of `1.0` and `1.1` | Valid | DLV-5.2 |
| 14g | A sheet of C6 `1.0` and one of `1.1`, with each of those fields | `ORN_DLV_SHEET_INVALID` naming the field | DLV-5.2 |
| 14h | `commands.end_sessions` without `{file}`, with it twice, or as `--file={file}`; `{file}` in `commands.start` or in `commands.count_private_loss` | `ORN_DLV_SHEET_INVALID` | DLV-5.6 |
| 14i | `apply_aliases` without `undo_aliases`; a client identifier without its secret; an order in a `tool` | `ORN_DLV_SHEET_INVALID` | DLV-6.9, DLV-7.9 |
| 14j | `backup.signature_path` = `//other.example`, `https://other.example`, `/a/../b` or `/a?b`; with the method `none` | `ORN_DLV_SHEET_INVALID` | DLV-10.9 |
| 14k | A sheet of C6 `1.3` without `describe_import`, `import` and `own_secrets`, and with them, in a `service` and in a `tool`; a sheet of `1.2` with each | Valid; `ORN_DLV_SHEET_INVALID` naming the field | DLV-5.2, DLV-6.10, DLV-10.11 |
| 14l | One of the two without the other; `import` without `{key_file}`, with `{archive}` twice or as `--from={archive}`; `{archive}` in `commands.restore` | `ORN_DLV_SHEET_INVALID` | DLV-5.6, DLV-10.11 |
| 15 | One `durable` place with `configuration_key` = `null` and `places` = `["directory"]` | Accepted; no finding | DLV-9.6 |
