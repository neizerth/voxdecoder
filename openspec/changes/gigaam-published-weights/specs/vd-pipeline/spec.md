# Spec Delta

## ADDED Requirements

### Requirement: Termux local executor
On Termux, `vd-pipeline run` SHALL execute the capability DAG locally on CPU.

#### Scenario: Termux pipeline run
- **WHEN** the operator runs `vd-pipeline run` under Termux with converted GigaAM weights and required tools present
- **THEN** the Job DAG executes on that host
