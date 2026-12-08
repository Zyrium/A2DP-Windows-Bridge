---
title: 連携するツール
layout: default
parent: ホーム
nav_order: 2.6
---

# 連携するツール
{: .no_toc }

BlueCaster と組み合わせて使えるサードパーティのアプリです。ユーザーやアプリの作者からの報告をもとに載せています。

{: .warning }
これらのツールは **BlueCaster の一部ではありません**。BlueCaster プロジェクトは開発、テスト、サポートを行っておらず、責任も負いかねます。問題は各ツールのプロジェクトに報告してください。

## 目次
{: .no_toc .text-delta }

1. TOC
{:toc}

## アプリとツール {#apps-and-tools}

| ツール | BlueCaster と組み合わせてできること | 必要なもの | ライセンス | 報告者 |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | OPPO、Sony、HUAWEI、Xiaomi などのイヤホンやヘッドホンの操作（[詳細](#encodeck)） | EncoDeck 1.11.0 以降 | GPL-3.0 | 作者、[#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck {#encodeck}

- BlueCaster の Bluetooth リンクを通じて、バッテリー残量を表示し、ノイズコントロール、EQ、ジェスチャーを設定します。
- ストリームの状態とコーデックの表示、プロファイルの開始と停止、音量の設定、WinUSB の割り当ての補助ができます。
- イヤホンの設定は、今のところエミュレーターでのみ確認しています。

## ツールを追加するには {#adding-a-tool}

BlueCaster と組み合わせて使えるツールをご存じなら、名前、リンク、ライセンス、できること、試したバージョンを添えて [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) で教えてください。ここに載っていても、推薦を意味するものではありません。

## ツールの作者の方へ {#for-tool-authors}

ツールは、BlueCaster のウィンドウと同じ名前付きパイプでコアと通信します。プロトコル、ツール向けのメソッド、RFCOMM パススルー、互換性のルールは[連携（IPC）](integration)で説明しています。プロトコルはバージョン間で変わる可能性があります。
