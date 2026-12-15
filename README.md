# Threat Mole
Threat Mole is an open-source project exploring a deeper approach to application security analysis: understanding how an application work through how its components connect to determine whether potentially vulnerable code can be reached through real application execution paths.

Traditional security scanners often identify vulnerable dependencies, suspicious code patterns, or known weaknesses in isolation. This project aims to provide the application-level context needed to understand what those findings mean.

The goal is to move beyond identifying potential vulnerabilities towards understanding risks associated with application behaviour, reachability, and security exposure.

**Project status**: Early development. The initial focus is JavaScript and Node.js applications.

## The Problem
Knowing that an application contains a vulnerable dependency does not necessarily tell us whether the vulnerable functionality is used.

Similarly, identifying a potentially dangerous function does not explain:
* Whether an external request can reach it.
* Which routes, handlers, and/or middleware lead to it.
* How data moves through the application.
* Whether relevant sanitization or security controls are applied.
* Whether the behavior can be observed during execution.

## Design Principles
* **Local-first by design**: No data will be shared outside the analyzing machine without consent.
* **Context over isolated findings**: A finding's risk is only interpretable through its context. That context must be shared with the finding.


## Current Development
The project is under active development. The initial implementation is focused on building the foundations for JavaScript and Node.js application analysis.

## Vision
The longer-term vision is to build a continuously updated model of an application's security-relevant behaviour.

That model could support three complementary perspectives:
* **Application security**: Identify exposure, potentially reachable vulnerabilities, and attack paths.

* **Software engineering**: Understand execution paths, dependencies, and the impact of code changes.

* **AI-assisted analysis**: Give AI agents structured, evidence-backed application context so they can investigate and validate security questions more effectively.

The ambition is not simply to build another vulnerability scanner. It is to build an application intelligence layer that makes security analysis more meaningful.