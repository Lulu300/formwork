---
title: Orbis Telemetry Pipeline
subtitle: Design and rollout plan
author: [Jane Doe, Sam Lee]
date: 2026-11-20
version: "1.2"
status: Draft
lang: en-US
toc: true
organization: Acme             # the kicker of report, spec, memo and docs
history:
  - { version: "1.0", date: 2026-10-02, author: Jane Doe, changes: First issue }
  - { version: "1.1", date: 2026-10-30, author: Sam Lee, changes: Capacity figures }
  - { version: "1.2", date: 2026-11-20, author: Jane Doe, changes: Rollout plan }
abstract: >-                  # read by the article, report and handout themes
  This document describes how the Orbis telemetry pipeline collects, buffers and
  stores device events for Acme, and how it will be rolled out to the Globex sites.
to: Platform steering group   # read by the memo theme
from: Jane Doe
---

# Introduction

The Orbis telemetry pipeline receives events from about forty thousand field devices,
checks them, and stores them for reporting. Today each site runs its own collector,
which makes upgrades slow and leaves gaps when a link goes down. This plan replaces
the site collectors with one regional service that buffers events at the edge and
forwards them in order. It keeps the existing message format, so devices need no
firmware change, and it keeps the reporting database as it is. The sections below
give the design, the expected load, and the steps of the rollout, with the risks we
know of and how we will handle them.[^scope]

## Goals

- **One collector per region**, run by the platform team.
- No lost events when a site link is down for up to 24 hours.
- Ordered delivery per device:
  1. events carry a sequence number;
  2. the forwarder holds back an event until the previous one is stored;
  3. gaps older than one hour are reported, then skipped.

### Out of scope

The reporting dashboards and the device firmware are not changed by this plan.

# Design

Each site keeps a small *edge buffer*. The buffer accepts events at once and forwards
them to the regional `collector` service, which writes them to the event store.

```mermaid
flowchart LR
  D[Devices] --> E[Edge buffer]
  E --> C[Regional collector]
  C --> S[(Event store)]
  C --> M[Metrics]
```

## Capacity

The table gives the expected load per region at the end of the rollout.

| Region | Sites | Devices | Events per second | Buffer (GB) |
|:-------|------:|--------:|------------------:|------------:|
| North  |    12 |  14,200 |             3,550 |          48 |
| Centre |     9 |  11,800 |             2,950 |          40 |
| South  |    15 |  13,600 |             3,400 |          46 |
| **Total** | **36** | **39,600** | **9,900** | **134** |

The buffer size follows from the event rate $r$, the mean event size $s$ and the
longest outage $T$ we must survive:

$$
B = r \cdot s \cdot T \quad\text{with}\quad T = 24\,\text{h},\; s \approx 160\,\text{B}
$$

## Configuration

The forwarder reads one file per site:

```yaml
site: north-07
collector: https://collector.north.orbis.example
buffer:
  path: /var/lib/orbis/buffer
  max_size_gb: 4
retry:
  initial: 2s
  max: 5m
```

> Keep the buffer on a local disk. A network share defeats the purpose of the buffer.

> [!WARNING]
> Do not shorten the retry delay below two seconds: a site that comes back after an
> outage would then flood the collector.

![Edge buffer cabinet at a pilot site](site.svg "Pilot site, North region")

# Rollout

The rollout runs one region at a time. Each step is checked against the metrics
before the next one starts.

- [x] Pilot at two North sites
- [x] Capacity test with replayed traffic
- [ ] North region
- [ ] Centre and South regions
- [ ] Remove the site collectors

> [!NOTE]
> The Globex sites join in the second quarter, after their network upgrade.

[^scope]: The plan covers the Acme regions only. The Globex sites follow the same steps later.
