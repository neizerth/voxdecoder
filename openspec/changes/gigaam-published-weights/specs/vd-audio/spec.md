# Spec Delta

## ADDED Requirements

### Requirement: Termux Runtime client
On Termux, `vd-audio` SHALL remain a Runtime API client of local `vd-srv` and SHALL NOT run a Job itself.

#### Scenario: Termux submit
- **WHEN** the operator runs `vd-audio` under Termux and `vd-srv` is reachable
- **THEN** `vd-audio` submits the Runtime request
- **AND** `vd-audio` does not execute the Job

#### Scenario: Termux Runtime down
- **WHEN** the operator runs `vd-audio` under Termux and `vd-srv` is unreachable
- **THEN** the process exits 4
- **AND** it does not start a daemon
