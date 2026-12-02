---
title: Orbis YAML anchors
defaults: &defaults
  owner: Acme
  region: EMEA
project:
  <<: *defaults
  name: Globex
reviewer: &reviewer Marie Martin
approver: *reviewer
---

The front matter uses an anchor, an alias and a merge key.
