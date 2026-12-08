---
title: Works With
layout: default
nav_order: 3.6
---

# Works With
{: .no_toc }

Third-party apps that work with BlueCaster, as reported by users or the apps' authors.

{: .warning }
These tools are **not part of BlueCaster**. The BlueCaster project does not make, test or support them, and takes no responsibility for them. Report problems to the tool's own project.

## Table of contents
{: .no_toc .text-delta }

1. TOC
{:toc}

## Apps and tools

| Tool | What it does with BlueCaster | Needs | License | Reported by |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | Earbud and headphone control for OPPO, Sony, HUAWEI, Xiaomi and others ([details](#encodeck)) | EncoDeck 1.11.0 or later | GPL-3.0 | Its author, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- Shows battery and sets noise control, EQ and gestures over BlueCaster's Bluetooth link.
- Shows the stream state and codec, starts and stops profiles, sets the volume and helps assign WinUSB.
- The earbud settings have been tried only in the emulator so far.

## Adding a tool

Know a tool that works with BlueCaster? Tell us in an [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) with its name, link, license, what it does and the versions you tried. A listing is not an endorsement.

## For tool authors

Tools talk to the core over the same named pipe as the BlueCaster window. [Integration (IPC)](integration) describes the protocol, the methods for tools, the RFCOMM passthrough and the compatibility rules. The protocol may still change between versions.
