---
title: 함께 쓰는 도구
layout: default
parent: 홈
nav_order: 2.6
---

# 함께 쓰는 도구
{: .no_toc }

BlueCaster와 함께 쓸 수 있는 타사 앱입니다. 사용자나 앱 제작자가 알려 준 것을 모았습니다.

{: .warning }
이 도구들은 **BlueCaster에 포함되지 않습니다**. BlueCaster 프로젝트는 이 도구들을 만들거나 테스트하거나 지원하지 않으며, 책임지지 않습니다. 문제가 있으면 해당 도구의 프로젝트에 알려 주세요.

## 목차
{: .no_toc .text-delta }

1. TOC
{:toc}

## 앱과 도구

| 도구 | BlueCaster와 함께 하는 일 | 필요 조건 | 라이선스 | 알려 준 사람 |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | OPPO, Sony, HUAWEI, Xiaomi 등의 이어폰과 헤드폰 제어([자세히](#encodeck)) | EncoDeck 1.11.0 이상 | GPL-3.0 | 제작자, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- BlueCaster의 Bluetooth 연결로 배터리를 표시하고 노이즈 컨트롤, EQ, 제스처를 설정합니다.
- 스트림 상태와 코덱을 표시하고, 프로필을 시작·중지하고, 볼륨을 설정하고, WinUSB 할당을 돕습니다.
- 이어폰 설정은 아직 에뮬레이터에서만 시험했습니다.

## 도구 추가하기

BlueCaster와 함께 작동하는 도구를 알고 계신가요? [이슈](https://github.com/SeiyaFunaokaJP/BlueCaster/issues)에 도구 이름, 링크, 라이선스, 하는 일, 시험한 버전을 적어 알려 주세요. 여기에 실렸다고 해서 추천한다는 뜻은 아닙니다.

## 도구 제작자를 위해

도구는 BlueCaster 창과 같은 named pipe로 코어와 통신합니다. [연동 (IPC)](integration)에서 프로토콜, 도구용 메서드, RFCOMM 패스스루, 호환성 규칙을 설명합니다. 프로토콜은 버전에 따라 아직 바뀔 수 있습니다.
