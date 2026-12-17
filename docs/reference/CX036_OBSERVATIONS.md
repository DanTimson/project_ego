# NH-001 reference index

`python3 tools/observation_index.py` twice with launcher EGO_OBSERVATIONS verified 42 WebPs,
index, notes and owner report; private stdout SHA256 both `2fe3dcbbd428813f296a884ba045087975f5e9c78f31e111ed20d3c6aaa88b00`.
`EGO_OBSERVATIONS=.local/cx036/obsbad python3 tools/observation_index.py` rejected a one-byte mutation
in copied index.json (hash mismatch, exit 2). `python3 -m pytest -q tests/test_observation_index.py`: 2 passed.

Optional exact filters combine: `--session NH-001 --version nh-25.0101
--tag progression --tag unit --id NH-001-005`. `--request ID` selects captures
cited by the request specification, not results. No matches is an error.

Prior visual readings: NH-001-005 shows two unit options, NH-001-007 three
hero icons plus a separate parameter increase, NH-001-008 four icons at level
10. Menu references 035/039/042 support version attribution, provisional
elsewhere. Neither chronology nor Genesis or newer NH equivalence follows.
Sequential confirmation and specialization behavior are separately attributed
in NH-001-OWNER_REPORT.md, not controlled findings.
