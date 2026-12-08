---
title: 配合使用的工具
layout: default
parent: 首页
nav_order: 2.6
---

# 配合使用的工具
{: .no_toc }

可与 BlueCaster 配合使用的第三方应用，信息来自用户或应用作者的报告。

{: .warning }
这些工具**不属于 BlueCaster**。BlueCaster 项目不制作、不测试、不支持这些工具，也不对其承担任何责任。遇到问题请向该工具自己的项目反馈。

## 目录
{: .no_toc .text-delta }

1. TOC
{:toc}

## 应用和工具

| 工具 | 与 BlueCaster 配合的功能 | 要求 | 许可证 | 报告者 |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | 适用于 OPPO、Sony、HUAWEI、Xiaomi 等品牌的耳塞和耳机控制（[详情](#encodeck)） | EncoDeck 1.11.0 或更高版本 | GPL-3.0 | 其作者，[#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- 通过 BlueCaster 的蓝牙链路显示电量，并设置降噪、EQ 和手势。
- 显示串流状态和编解码器，启动和停止配置文件，设置音量，并协助分配 WinUSB。
- 耳机设置目前只在模拟器中试过。

## 添加工具

知道可与 BlueCaster 配合使用的工具？请在 [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) 中告诉我们工具的名称、链接、许可证、功能和你试过的版本。列在这里并不代表我们认可该工具。

## 致工具作者

工具与 BlueCaster 窗口一样，通过同一个命名管道与核心通信。[集成（IPC）](integration)介绍了协议、供工具使用的方法、RFCOMM 直通和兼容性规则。协议在不同版本之间仍可能变化。
