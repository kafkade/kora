# kora-store test fixtures

## `library-v0.3.0/`

A library made by kora-store on kafkade-core v0.3.0 (kora `734bce1`), before kora
moved to v0.4.0 (spec 008 T001), by the ignored test `make_v0_3_0_fixture` in
`tests/reopen.rs`. It holds `batches()` from that file: synthetic shows and
episodes, an Up Next, played state and positions. It is encrypted with the test
suite's made-up `KEY` (`src/tests/support.rs`); no real library or key is in it.

`opens_a_v0_3_0_library` opens a copy and compares it with the same batches in
memory (spec 008 FR-002). Never make it again: on a later kafkade-core release the
test would make a library of that release, and the check would prove nothing.
The generator refuses to run while the folder exists.
