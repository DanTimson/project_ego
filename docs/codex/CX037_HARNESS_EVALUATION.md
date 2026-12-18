# CX-037 worker evaluation — 17 December 2026

Astra retained dependency scheduling, contracts, serde/wire validation, adapter,
benchmark design, all expectations, Cargo lock, gates, integration and reporting.
Two independent workers, one native fan-out (explicit selector `deepseek/deepseek-v4-flash`,
high, two slots); no retry, Pro escalation, substitution or extra sessions.
Used the verified native high selector rather than introducing a new external
launcher with unverified projection and telemetry for two files. No claim that
this beats the preferred external pool; evaluate an owner-isolated launcher next.

Each had a distinct empty temporary directory outside the repo, one prompt
with frozen Battlefield source (d4503b81290d4b6cd0818d1d87bcee12c16f4467575c91747c127832b10f2f18) and task-specific
contract, no project traversal or testing permitted, one exclusive file write
requested. Not a security sandbox: file and call counts do not prove absence
of other access. No session inspection. Checked directory membership, regular
non-linked files, exact source and parent type prefix before incorporation.

* kernel.rs: std-only `solve(&Request,&Query)` over supplied validated types;
  checked cost/sequence, stable sorted and heap, axial results. Reviewed
  neighbor order, stale pops, strict relaxation and occupancy. Returned
  discovery-order reachable rows: **not usable as-is**. Root sorted rows,
  formatted, subsequently made wire type private behind validation.
* heap.gd: typed 4.3 static path/reachable against existing Battlefield, only
  replace queue with min heap. Reviewed parallel arrays, last removal and
  counter ties. Integrated unchanged as experimental comparator.

Raw worker bytes and logs not included. SHA-256 and collected session telemetry
(input/output tokens as reported; USD nominal, not subscription charges):

```text
kernel.rs prompt 472a4cea3d4e32ff4c5c569e6a9269241e047eafc4a15698669753ab637afdd2
kernel.rs output 58dbc1d19371783cc911cab16f443e2158e67cc5ec53a7e92adbc1747282f852
heap.gd prompt 219be0c597bd07a1d497a5f46639b8420aea4e154bb225ca8b83e81a87cf91b7
heap.gd output 4eb73b877e75149760e0cd85ab8a6f3143b5857bb41ae2c94da0a93211101eaf
heap sub-53623d50 103390ms 1 tool 41602/12018 tokens $0.008069724
kernel sub-6b8d05c6 159839ms 1 tool 54282/24363 tokens $0.015534756
```

Admission 0.666s parent wall. Durations overlap including unrelated
baseline work; not net savings. Parent token/cost and active review time,
cache breakdown and independent syscall audit unavailable. No provider
errors reported. Both integrated after review and exercised on identical
ordered results (see architecture evaluation). Reuse only with independent
acceptance, explicit ordering examples and pinned dependency hashes. Do not
infer broad model quality, cost efficiency or isolation from two completions.
