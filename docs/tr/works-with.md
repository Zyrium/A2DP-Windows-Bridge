---
title: Uyumlu araçlar
layout: default
parent: Ana sayfa
nav_order: 2.6
---

# Uyumlu araçlar
{: .no_toc }

Kullanıcıların veya uygulama yazarlarının bildirdiğine göre BlueCaster ile çalışan üçüncü taraf uygulamalar.

{: .warning }
Bu araçlar **BlueCaster'ın parçası değildir**. BlueCaster projesi bu araçları geliştirmez, test etmez ve desteklemez. Proje, bu araçlar için hiçbir sorumluluk kabul etmez. Sorunları aracın kendi projesine bildirin.

## İçindekiler
{: .no_toc .text-delta }

1. TOC
{:toc}

## Uygulamalar ve araçlar

| Araç | BlueCaster ile ne yapar | Gereksinimler | Lisans | Bildiren |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | OPPO, Sony, HUAWEI, Xiaomi ve diğer markaların kulak içi kulaklıklarını ve kulaklıklarını denetler ([ayrıntılar](#encodeck)) | EncoDeck 1.11.0 veya üzeri | GPL-3.0 | Aracın yazarı, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- BlueCaster'ın Bluetooth bağlantısı üzerinden pil durumunu gösterir; gürültü denetimini, ekolayzeri ve hareketleri ayarlar.
- Akış durumunu ve codec'i gösterir, profilleri başlatıp durdurur, ses düzeyini ayarlar ve WinUSB atamaya yardımcı olur.
- Kulak içi kulaklık ayarları şimdiye kadar yalnızca öykünücüde denendi.

## Araç ekleme

BlueCaster ile çalışan bir araç biliyor musunuz? Aracın adını, bağlantısını, lisansını, ne yaptığını ve denediğiniz sürümleri bir [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) açarak bize bildirin. Listede yer almak bir öneri anlamına gelmez.

## Araç geliştiriciler için

Araçlar, BlueCaster penceresinin kullandığı adlandırılmış kanal üzerinden çekirdekle iletişim kurar. [Entegrasyon (IPC)](integration) sayfası protokolü, araçlar için yöntemleri, RFCOMM geçişini ve uyumluluk kurallarını açıklar. Protokol sürümler arasında hâlâ değişebilir.
