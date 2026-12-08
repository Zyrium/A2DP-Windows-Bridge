---
title: Önceki sürümlerden yükseltme
layout: default
parent: Ana sayfa
nav_order: 1.5
---

# Önceki sürümlerden yükseltme
{: .no_toc }

Bu sayfa, eski bir sürümden yükseltirken nelerin değiştiğini ve önceki sürümlerin nasıl davrandığını açıklar. Yeni kullanıcılar bu sayfayı atlayabilir.

## İçindekiler
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## v1'den yükseltme {#from-v1}

Kurulum programını v1'in üzerine çalıştırın. Profiller, kulaklık eşleştirmeleri ve üretici yazılımı dosyaları korunur. Bu nedenle kulaklığı yeniden eşleştirmeniz gerekmez.

- Kurulum programının **Kurulmaya hazır** sayfası, önce kaldıracağı önceki sürümleri (v1 veya herhangi bir 2.0.x) listeler.
- v1 çalışıyorsa kurulum programı v1'i kapatmanızı ister.
- Kurulum programı v1'i kaldırır, ancak ayarlar klasörünü korur.
- Zadig ile zaten WinUSB atanmış bir bağdaştırıcı bu sürücüyü korur.
- **Windows ile başlat** açıktıysa Windows artık yeni sürümü başlatır.
- v2 ilk başlatmada v1 ayarlarını okumadan önce `%APPDATA%\BlueCaster\backup\v1\` klasörüne kopyalar.
- WinUSB kullanan bağdaştırıcıların tümü v1 ile kurulduysa kaldırma programında bu bağdaştırıcıların kaydı yoktur. Bu durumda **Orijinal Bluetooth sürücüsünü geri yükle** varsayılan olarak kapalıdır.

## 2.0.x'ten (A2DP Windows Bridge) yükseltme {#from-2x}

BlueCaster 3.0.0, A2DP Windows Bridge'in yeni adıdır. Kurulum programını yüklü 2.0.x sürümünün üzerine çalıştırın. Kurulum programı eski sürümü otomatik olarak kaldırır ve ayarlarınızı korur.

- Başlat menüsü girdisinin ve **Windows ile başlat** girdisinin adı "BlueCaster" olarak değişir.
- 3.0.0 ilk başlatmada `%APPDATA%\A2DPWB` klasörünü `%APPDATA%\BlueCaster` olarak yeniden adlandırır ve dosyaları alt klasörlere ayırır (bkz. [Ayarlar ve dosyalar](architecture#settings-and-files)).
- `backup\v2\` klasörü, 2.0.x ayarlarının ve eşleştirmelerinin bir kopyasını tutar. 2.0.2'ye geri dönmek için bu dosyaları `%APPDATA%\A2DPWB` klasörüne geri kopyalayın.
- Kulaklık, yeniden eşleştirene kadar eski Bluetooth adı "A2DPWB"yi göstermeye devam edebilir.
- 3.0.0'da çekirdeğin adlandırılmış kanalının adı değişti. Çekirdekle iletişim kuran araçların yeni adı kullanması gerekir (bkz. [Entegrasyon (IPC)](integration)).

## Önceki sürümlerden gelen ayarlar {#usage-earlier}

### Profiller ve codec ayarları {#profiles-merge}

- 2.0.2'den önceki sürümlerde herhangi bir cihaz için codec seçen ayarlar, otomatik seçim kapalı olarak başlar.
- Önceki bir sürümün kaydettiği ve codec'te artık bulunmayan bir kalite (aptX Adaptive'in Standard / Mobile değerleri, AAC'nin alt düzeyleri, ...) Yüksek olarak yüklenir.
- Önceki bir sürümde Düşük gecikme olarak ayarlanan aptX Adaptive, **aptX Adaptive LL** kartında görünür.
- Önceki sürümler bir cihaz için birden çok profil oluşturmanıza olanak tanıyordu. Codec'ler ekranının bulunduğu bir sürüm ilk kez başladığında en son kullanılan profili (yoksa ilk profili) korur ve diğer profilleri bu profilde birleştirir.
- Birleştirme, diğer profillerin codec ayarlarını (kalite, örnekleme hızı, bit derinliği, ABR, SBC ayarı) ilgili codec'ler için korur. Bu profillerin adları, çıkış kaynakları ve paket boyutları korunmaz.
- Özgün `profiles.json`, ayarlar klasörüne bir kez `profiles-before-codecs.json` olarak kaydedilir.
- 2.0.2 ön sürümlerindeki **Otomatik sırası…** ayarı (geliştirici modunda tüm cihazlar için tek bir sıra) artık kullanılmıyor. Her cihazın artık kendi sırası vardır.

### Codec geri dönüşü {#codec-fallback-earlier}

- Önceki sürümlerde bunun yerine **Bu codec kullanılamıyorsa desteklenen başka bir codec kullan** seçeneği vardı. Geri dönüş artık her zaman açıktır.
- Bazı 2.0.2 ön sürümleri en iyi codec'e değil, seçilen codec'in hemen altındaki codec'e geri dönüyordu.

### En büyük medya paketi boyutu {#max-packet-earlier}

- Paket boyutu eskiden bir profil ayarıydı (**Gelişmiş** altında). Bir cihaz, kendisi için korunan profilin değerini alır (bkz. [Profiller ve codec ayarları](#profiles-merge)).
- v1'in 1.1'den önce kaydettiği profiller, o sırada genel olarak ayarlanmış değeri alır.

### LE Audio codec'i {#le-audio-earlier}

- Önceki sürümler varsayılan olarak LC3 LL kullanıyordu ve LC3 LL seçildiğinde bu seçimi kaydetmiyordu. LC3 LL kullanan bir cihaz artık LC3 ile başlar.
- LC3 olarak ayarlanmış bir cihaz LC3'ü korur.

### Windows ile başlatma {#autostart-v1}

v1 her zaman bildirim alanında başladığı için v2'yi v1'in üzerine yüklemek **Bildirim alanında başlat** seçeneğini açar.

### Ses düzeyi {#volume-earlier}

Önceki sürümlerde bir cihaz, başka bir çıkış cihazının ses düzeyini izleyebiliyordu (geliştirici modunda). Bu seçim artık kullanılmıyor.

### Eşleştirmeler {#pairings-v1}

v2, v1'in kaydettiği bağlantı anahtarlarını okur. Bu nedenle v1 ile eşleştirilmiş kulaklıklar yeniden eşleştirme gerekmeden yeniden bağlanır.

## Önceki sürümlerden donanım notları {#hardware-earlier}

- **Markasız RTL8761B USB bağdaştırıcısı (0BDA:A729)**: 2.0.2'den beri otomatik algılanır. Önceki sürümlerde yonga olarak RTL8761BU'yu seçin.
- **Yerleşik Realtek RTL8852BE (0BDA:4853)**: 2.0.2-beta.1'den beri tanınır.
- **ASUS BT400**: Windows 10 22H2 altında v1 (1.0.12–1.0.17) ile bildirildi.
- **"MA530" bağdaştırıcısı**: v1.0.9 ile bildirildi. **UGREEN Bluetooth 5.4 ve 6.0 USB bağdaştırıcıları**: 2.0.1 ile bildirildi.
- **Grado GW100x**: 1.0.9'da aptX Adaptive kodlayıcısı yoktu. Bu sürüm klasik aptX gönderiyordu.
- **LHDC V5**: İlk kez v1.1.1-beta.1'de 1000 kbps / 192 kHz'de doğrulandı ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). v2 aynı kodlayıcıyı kullanır.
- **aptX Adaptive**: İlk kez 2.0.2-beta.6'da EarFun Air Pro 4+ üzerinde 48 kHz'de doğrulandı ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4**: 2.0.2-beta.18'deki tek seferlik Hi-Res isteği bu kulak içi kulaklıklarda henüz doğrulanmadı.
- **Huawei FreeBuds Pro 4**: 1.0.16'da yalnızca SBC ve AAC sunuyordu. Sonraki sürümler LDAC seçildiğinde kulaklığı "önce ses kalitesi" moduna geçirir.
- **Huawei FreeBuds Neo**: 2.0.1'de yalnızca SBC ve AAC sunuyordu. LDAC, 2.0.2-beta.13'ten beri çalışıyor.
- **EDIFIER W820NB**: 1.0.16'da LDAC başarısız oldu. 1.0.17'de bir düzeltme yayımlandı, ancak henüz doğrulanmadı.
- **EncoDeck**: Kulak içi kulaklık ayarları için RFCOMM geçişi, BlueCaster 2.0.2-beta.10 veya üzerini gerektirir.

## Şimdiye kadarki kablosuz bağlantı bildirimleri {#wireless-reports}

### Radyo sorunu gibi görünen uygulama hataları {#wireless-app-bugs}

Hepsi geçerli sürümde düzeltildi:

- 2.0.1, sanal kablo sesi geç ilettiğinde sesi gerçek zamandan hızlı gönderiyordu. Bu yüzden ses birkaç saniye çalıp birkaç saniye kesiliyordu.
- Bağlantıyı kes > Bağlan sonrasında akış, uygulama yeniden başlatılana kadar takılıyordu.
- Uyku modundan, uzun bir oturumdan veya çok sayıda yeniden başlatmadan sonra eskimiş bir Bluetooth yığını bağlanmayı reddediyordu.
- 2.0.2'den önce Bağlantıyı kes bağlantıyı açık tuttuğu için kulaklık bir telefona bağlanamıyordu.

### Bildirimlerin asıl nedenleri {#reports}

Şimdiye kadarki tüm kablosuz bağlantı bildirimleri, sonunda bulunan nedene göre gruplandırılmıştır.

| Neden | Bildirimler | Örnekler |
|:--|:--|:--|
| **Ortam**: radyo, konum, başka bir cihaz | Yaklaşık üçte biri | Aynı kanallarda 2,4 GHz Wi-Fi, bağdaştırıcının yanında bir oyun faresi alıcısı, etkin ikinci bir Bluetooth bağdaştırıcısı, çift bağlantı ve çalışan bir yardımcı uygulama, tamamen kablosuz kulak içi kulaklıklarda pay bırakmayan bir bit hızı, küçük kulak içi kulaklıklarda zayıf sinyal, aslında kaydedilmiş bir web sayfası olan üretici yazılımı dosyası |
| **Kulaklık**: bilgisayara ne sunduğu | Yaklaşık dörtte biri | Yalnızca Huawei'nin ses kalitesi modundan sonra sunulan LDAC, kulaklığın kendi modu nedeniyle 400 kbps ile sınırlanan LHDC V5, OPPO'nun protokolüyle ayarlanan Hi-Res, telefon için ayrılmış bir codec |
| **Uygulama**: BlueCaster'daki bir hata, hepsi düzeltildi | Yarıdan az | Sanal kabloyla sesin gerçek zamandan hızlı gönderilmesi, Bağlantıyı kes > Bağlan sonrasında takılma, uyku modu veya çok sayıda yeniden başlatmadan sonra eskimiş Bluetooth yığını, Bağlantıyı kes sonrasında açık kalan bağlantı, önce bağlanan kulaklığın yanlış anahtar sanılması, LDAC'ı gizleyen bir codec önbelleği, tanınmayan bağdaştırıcılar (bir yonga, bir USB sınıfı, henüz etkin olmayan bir sürücü bağlaması) |

Öne çıkanlar:

- **Takılmalar ve ses kesintileri**, uygulama (2.0.1'deki ve ilk 2.0.2 betalarındaki zamanlama hataları) ile ortam arasında **yaklaşık eşit dağılıyor**. Ölçülen iki parazit vakası aynı görünüyor: gönderilen bit hızı 550 ile 800 kbps arasına düşüyor, gönderim kuyruğu doluyor ve bağdaştırıcının kanal haritası 79 kanalın 79'unu kötü olarak işaretliyor.
- **Bağlantı sorunları çoğunlukla uygulamadan kaynaklanıyordu** ve neredeyse hepsi tek bir senaryodaydı: kulaklığın açıldıktan sonra bağlantıyı kendisi başlatması. Bluetooth öykünücüsü bu senaryoyu yeniden oluşturamadığı için bu düzeltmeler kullanıcıların günlüklerine dayanıyor.
- **"Codec eksik" ve "bit hızı takılı kaldı" sorunlarının kaynağı kulaklıktı**: Bilgisayara ne sunulacağına kulaklık karar veriyor ve bu karar genellikle kulaklığın yardımcı uygulamasından etkileniyor.
- Bazı sorunlar **radyo sorunu gibi görünse de değildi**: Bir modelde AAC ile sessizlik (çerçeve biçimi), kulaklık kapandıktan sonra sanal kabloda kalan Windows çıkışı, codec değişikliği için yeniden bağlanırken hoparlörlerden birkaç saniye ses gelmesi ve kablolu kulaklıktan da ses gelmesi (sistem geri döngüsünün çalışma şekli).

### Denetim listesinin dayandığı bulgular {#wireless-findings}

- **İkinci bağdaştırıcı ve çift bağlantı**: Uzun süredir test eden bir kullanıcı, kararsız bağlantıların ve codec değişimlerinin nedeni olarak bu ikisini gösterdi. Yardımcı uygulamanın bağlantısı kesildiğinde codec değişimi çok daha sorunsuz hale geldi.
- Bir kulaklık, LE Audio açık bir telefona bağlıyken ilk bağlantıyı reddetti.
- AFH'yi yönlendirecek Wi-Fi bağdaştırıcısı olmayan bir bilgisayarda, bağdaştırıcının yanındaki bir oyun faresi alıcısı bağlantıyı yaklaşık 750 kbps ile sınırladı. Bağdaştırıcı 79 kanalın 46'sına kadarını kötü olarak işaretledi. Bu bağlantıda 500 kbps'nin üzerindeki her bit hızında ses kesilirken ABR ile hiç kesinti olmadı.
- Bağdaştırıcıdan bir metre uzaktaki kulak içi kulaklıkların sinyali yine de zayıftı. Bu zayıf sinyal, bit hızı sınırına yakın değerlerde birkaç dakikada bir ses kesintisine yol açtı.
- SBC yeteneği 53'e izin veren ucuz kulak içi kulaklıklarda, 36'nın üzerindeki bitpool ile SBC XQ sessiz kaldı. Aynı kulaklıklarda LDAC kararlı çalışırken LHDC V5 rastgele kesildi.
- Temiz bir bağlantı yüksek bit hızını taşıyabilir: Bir dizüstü bilgisayarın yerleşik bağdaştırıcısı LDAC 990 kbps'yi 5 dakika boyunca 0 paket kaybıyla aktardı.
