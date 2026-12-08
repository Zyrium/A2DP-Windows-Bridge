---
title: 搭配使用的工具
layout: default
parent: 首頁
nav_order: 2.6
---

# 搭配使用的工具
{: .no_toc }

以下是可與 BlueCaster 搭配使用的第三方應用程式，由使用者或工具作者回報。

{: .warning }
這些工具 **不屬於 BlueCaster**。BlueCaster 專案並未製作、測試或支援這些工具，也不承擔任何責任。問題請向該工具的專案回報。

## 目錄
{: .no_toc .text-delta }

1. TOC
{:toc}

## 應用程式與工具

| 工具 | 與 BlueCaster 搭配時的功能 | 需求 | 授權 | 回報者 |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | 控制 OPPO、Sony、HUAWEI、小米等品牌的耳機（[詳細資訊](#encodeck)） | EncoDeck 1.11.0 以上 | GPL-3.0 | 工具作者，[#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck {#encodeck}

- 透過 BlueCaster 的藍牙連結顯示電量，並設定降噪、EQ 與手勢。
- 顯示串流狀態與編解碼器、啟動及停止設定檔、設定音量，並協助指派 WinUSB。
- 耳機設定目前只在模擬器中試過。

## 新增工具

知道可與 BlueCaster 搭配使用的工具嗎？請開一個 [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) 告訴我們工具名稱、連結、授權、功能，以及您試過的版本。列在這裡並不代表背書。

## 給工具作者

工具與核心透過具名管道通訊，這條管道與 BlueCaster 視窗使用的相同。[整合 (IPC)](integration) 說明了通訊協定、供工具使用的方法、RFCOMM 轉送與相容性規則。通訊協定在不同版本之間仍可能變更。
