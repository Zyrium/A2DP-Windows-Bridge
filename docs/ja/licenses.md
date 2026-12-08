---
title: ライセンス
layout: default
parent: ホーム
nav_order: 5
---

# ライセンス

BlueCaster は **Apache License 2.0** と **MIT License** のデュアルライセンスで、どちらか一方を選んで利用できます（SPDX `Apache-2.0 OR MIT`）。

ライセンス文:

- [LICENSE](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/LICENSE)
- [LICENSE-APACHE](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/LICENSE-APACHE)
- [LICENSE-MIT](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/LICENSE-MIT)

{: .warning }
配布している `bluecaster-core.exe` には [BTstack](https://github.com/bluekitchen/btstack) が含まれています。BTstack のライセンスは、**個人的かつ非商用の目的** に限って使用と再配布を認めています。BlueCaster はプログラム一式としてのみ配布しているため、この制限はリリース全体に適用されます。商用ライセンスは BlueKitchen GmbH から入手できます。

## サードパーティのコンポーネント

サードパーティのコンポーネントは、すべて **[THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md)** にまとめてあります。

- **コンポーネント**: BTstack、libldac、libopenaptx、fdk-aac、LHDC V5 エンコーダー、libopus、SSC エンコーダー、aptX Adaptive エンコーダー、Rust のクレート、GPUI など。
- **各コンポーネントの記載内容**: 固定バージョン、ライセンス、義務、特許・商標・認証についての注意。

ファイルとライセンス文の場所:

- **インストーラーとポータブル zip**: どちらにも、THIRD_PARTY_LICENSES.md と各ライセンス文が入っています。プログラムと同じ場所の `licenses/` フォルダーにあります。
- **このソフトについて**: バージョンごとのファイルへのリンクがあります。
