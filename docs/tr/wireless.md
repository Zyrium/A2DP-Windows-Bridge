---
title: Ses kesintileri ve bağlantı sorunları
layout: default
parent: Ana sayfa
nav_order: 2.4
---

# Ses kesintileri ve bağlantı sorunları
{: .no_toc }

Ses kesiliyor veya duruyor, bağlantı kurulamıyor ya da bit hızı beklenenden düşük mü? [Sorun bildirmeden](#reporting) önce aşağıdaki yaygın nedenleri denetleyin.

## İçindekiler
{: .no_toc .text-delta }

1. TOC
{:toc}

## Önce bunları denetleyin {#checklist}

Şimdiye kadarki "zayıf bağlantı" bildirimlerinin çoğu bu nedenlerden birine dayanıyordu. Bluetooth, 2,4 GHz bandını Wi-Fi ve diğer kablosuz cihazlarla paylaşır ve kulak içi kulaklıkların antenleri çok küçüktür.

{: .note }
Denetimleri tek tek deneyin ve her denetimden sonra birkaç dakika dinleyin. Ses kesintileri durursa nedeni buldunuz demektir. Hata raporu formunda her denetim için bir onay kutusu vardır.

### 1. Bu bilgisayardaki diğer Bluetooth bağdaştırıcılarını kapatın

Bilgisayarın yerleşik Bluetooth'u, BlueCaster'ın bağdaştırıcısının yanında sinyal göndermeye devam eder. Ayrıca bilgisayardaki kulaklık uygulaması yerleşik bağdaştırıcı üzerinden bağlanabilir ve kulaklığa ikinci bir bağlantı açabilir.

**Yapılacaklar**: Yerleşik bağdaştırıcıyı en azından test süresince Aygıt Yöneticisi'nde devre dışı bırakın. BlueCaster etkin başka bir bağdaştırıcı algıladığında Giriş ekranında bir uyarı gösterir.

### 2. Kulaklığa yalnızca tek bir bağlantı bırakın

Her bağlantı, radyo kanalında süre kaplar. Çoklu nokta (çift bağlantı) açıkken bazı kulaklıklar daha az codec veya daha düşük bir bit hızı da sunar. Sony kulaklıklar LDAC'ı kapatır. Kulaklığın yardımcı uygulamasını yalnızca pil veya ekolayzer için kullansanız bile bu uygulama da bir bağlantı sayılır.

**Yapılacaklar** (test için):

1. Kulaklığın uygulamasında çift bağlantıyı kapatın.
2. Telefonda Bluetooth'u kapatın.
3. Telefondaki ve bilgisayardaki yardımcı uygulamayı kapatın.
4. BlueCaster'dan yeniden bağlanın.

### 3. Bağdaştırıcının yerini değiştirin

- Bir **USB 2.0 bağlantı noktası** veya kısa bir USB uzatma kablosu kullanın. USB 3 bağlantı noktaları 2,4 GHz bandında parazit yayar.
- Bağdaştırıcıyı fare, klavye ve kulaklık seti alıcıları gibi **diğer kablosuz alıcılardan uzak tutun**.
- Bağdaştırıcının **kulaklığı doğrudan görmesini** sağlayın. Bağdaştırıcıyı masanın üzerine taşıyan bir uzatma kablosu en çok işe yarar.

### 4. 2,4 GHz Wi-Fi'yi bağlantıdan uzak tutun

Bu bilgisayarı 5 veya 6 GHz Wi-Fi'ye bağlayın. Mümkünse telefonu ve yakındaki cihazları da 5 veya 6 GHz'e geçirin.

AFH Otomatik olarak ayarlıyken BlueCaster, bağdaştırıcıya bu bilgisayarın 2,4 GHz Wi-Fi kanalından kaçınmasını söyler. Bilgisayar kablolu ağa bağlıysa, Wi-Fi'si yoksa veya yönlendiricinin 2,4 GHz ağında değilse:

1. Yönlendiricinin kanalını yönetim sayfasında veya bir Wi-Fi analiz uygulamasıyla bulun.
2. Kanal kendiliğinden değişiyorsa yönlendiricide sabit bir kanal ayarlayın.
3. Kanalı **Bağdaştırıcılar > Radyo > Wi-Fi kanallarından kaçın > El ile** altına girin, örneğin `6` veya `11`.

Bir bildirimde bu ayar, LDAC 990 kbps kayıplarını 5 dakikada yaklaşık 1.700 paketten 15 dakikada 33 pakete düşürdü. Bkz. [Bağlantı kalitesi ve AFH](usage#link-quality).

### 5. Bağlantıya pay bırakın

Bir Bluetooth bağlantısı en iyi durumda 1 Mbps'nin biraz üzerinde veri taşır. LDAC 990 kbps, LHDC V5 900 veya 1000 kbps ve yüksek bitpool ile SBC XQ, yeniden iletimler için neredeyse hiç yer bırakmaz. Tamamen kablosuz kulak içi kulaklıklar ayrıca sesi iki kulaklık arasında aktarır.

**Yapılacaklar**:

- **ABR**'yi veya bir alt adımı deneyin: LDAC 660, LHDC V5 500, bitpool 29 ile 36 arasında SBC XQ.
- Ses kesintileri **SBC veya AAC** ile de sürüyorsa neden bit hızı değildir.
- Kulaklığı bir telefonla eşleştirin ve aynı yerde aynı codec'i ve bit hızını deneyin. Ses orada da kesiliyorsa sınır kulaklık tarafındadır.

### 6. BlueCaster'ı güncelleştirin

Radyo sorunu gibi görünen birkaç takılma aslında uygulama hatasıydı ve geçerli sürümde düzeltildi ([Güncelleştirmeler](usage#updates)).

## Bağlantı kalitesini okuma {#link-quality}

**Tanılama > Bağlantı kalitesi** (ve Giriş ekranındaki grafik), sorunun radyoda mı, bilgisayarda mı yoksa uygulamada mı olduğunu gösterir. Sorun sırasında alınmış bir ekran görüntüsünü raporunuza ekleyin.

| Gördüğünüz | Anlamı | İşaret ettiği |
|:--|:--|:--|
| **Sinyal (ideale göre)** yaklaşık -25 dB veya altında | 0, bağdaştırıcı için ideal düzeydir. -30'da ses yine çalabilir, ancak hiç pay kalmaz | Radyo: mesafe, vücudunuz, bağdaştırıcının konumu |
| **Gönderim kuyruğu** dolu, **Atılan paketler** artıyor, bit hızı codec'inkinin altında | Bağlantı şu anda bu bit hızını taşıyamıyor | Parazit veya çok yüksek bir bit hızı |
| **Kanal atlama (AFH)** dalgalanıyor veya paketler kaybolurken 79'da takılı kalıyor | Bağdaştırıcı kanalları kötü olarak işaretliyor | Parazit: Wi-Fi, diğer alıcılar, ikinci bir Bluetooth bağdaştırıcısı |
| **Yakalamada atılan ses** artıyor, Giriş ekranında **Bilgisayar meşgul** yazıyor | Bilgisayar sesi zamanında iletemedi | Bilgisayar: yük, yakalama cihazı, sanal kablo |
| Her şey normal görünüyor, ancak ses yok veya takılıyor | Bağlantı ve bilgisayar sorunsuz | Uygulama veya kulaklık: Tanılama paketiyle birlikte bildirin |

Bilgisayar, kulaklığa neyin ulaştığını göremez. [Eş alıcı testi](advanced#receiver) bunu bir Linux bilgisayarla ölçer.

## Kulaklığın kararları {#headphones}

Kulaklık, hangi codec'leri ve bit hızlarını kabul ettiğini BlueCaster'a bildirir. BlueCaster da Android gibi bu bilgiye uyar. Bu nedenle "yalnızca 400 kbps" veya "LDAC yok" çoğu zaman bir bağlantı sorunu değildir. Kulaklığın neler sunduğunu görmek için [Açıkça seçilen codec sunulmuyor](usage#codec-fallback) bölümünü okuyun.

- **Huawei FreeBuds** LDAC'ı yalnızca "ses kalitesine öncelik ver" modunda ve çoklu bağlantı kapalıyken sunar. Otomatik seçim kapalıyken LDAC'ı seçtiğinizde BlueCaster bu modu ister.
- **LHDC V5 kulaklıklar** en yüksek bit hızını çoğunlukla uygulamalarındaki mod üzerinden belirler (örneğin 96 kHz modunda 400 kbps, 192 kHz modunda 1000 kbps).
- **OPPO kulak içi kulaklıklar**: ABR kapalıyken LHDC V5 akışı başladığında BlueCaster Hi-Res ister ve bir kez yeniden bağlanır. Bu davranış henüz gerçek kulaklıklarda doğrulanmadı.
- **ABR**, Android'de olduğu gibi LHDC V5'i 400 kbps veya altında tutar.
- Kulaklığın **başka bir cihaz için ayırdığı** codec, o cihaz bağlı olduğu sürece görünmez ([ayrıntılar](usage#sep-in-use)).

## Bağlantı kurulamıyor {#connecting}

Giriş ekranındaki hata ne olduğunu söyler. Her ileti [Bağlantı zaman aşımları](usage#connection-timeouts) bölümünde açıklanır. Radyoyla ilgili iletiler:

| İleti | Neden | Yapılacaklar |
|:--|:--|:--|
| **Cihaz yanıt vermedi** (Page Timeout) | Cihaz kapalı, kapsama alanı dışında veya eşleştirme modunda değil. Ya da bağdaştırıcıya üretici yazılımı yüklenmemiş | Cihazı açın, yaklaştırın veya eşleştirme moduna alın. **Bağdaştırıcılar** ekranı üretici yazılımının durumunu gösterir |
| **Bağlantı hemen koptu** | Radyo koşulları veya kulaklık başka bir cihazla meşgul | Yeniden deneyin veya bağdaştırıcının yerini değiştirin |
| **Kimlik doğrulama başarısız oldu** veya günlükte `signaling connection failed (0x66)` | Kulaklık, genellikle Windows Bluetooth'uyla yapılmış önceki bir eşleştirmenin anahtarını tutuyor | Aşağıdaki adımlara bakın |
| Günlükte `(0x67)` | Kulaklık, LE Audio açık bir telefon gibi başka bir cihazla meşgul | Aşağıdaki adımlara bakın |

Anahtar veya meşgul hatasında:

1. Diğer cihazların bağlantısını kesin.
2. Kulaklığın uygulamasında LE Audio'yu kapatın.
3. Kulaklığı eşleştirme moduna alın ve bir kez bağlanın.

Şunları da denetleyin:

- **Üretici yazılımı olmayan Realtek bağdaştırıcısı**: Tarama hiçbir şey bulmaz ve her bağlantı zaman aşımına uğrar. Üretici yazılımı dosyasının kaydedilmiş bir web sayfası değil, gerçek bir `.bin` dosyası olduğundan emin olun.
- **Kulaklık telefona bağlanmıyor**: **Bağlantıyı kes** kulaklığı serbest bırakır. Cihazlar arasında kulaklığı kapatıp açarak geçiş yapıyorsanız **Otomatik olarak yeniden bağlan** seçeneğini kapatın.

## Sorun bildirme {#reporting}

Denetimler nedeni bulamadıysa bir [hata raporu](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) açın ve denediklerinizi işaretleyin. Nedeni bulmamıza yardımcı olmak için:

1. **Tanılama > Sorun bildir** bölümünde **Ayrıntılı günlük kaydı** ayarını **Ayrıntılı (debug)** olarak belirleyin ve sorunu yeniden oluşturun.
2. **Tanılama paketi**: **HCI yakalamalarını ekle** açıkken **Tanılama paketi > Kaydet…**, ardından **GitHub'da bildir**.
3. Sorun sırasında alınmış bir **Bağlantı kalitesi ekran görüntüsü**.
4. Sorunun **SBC veya AAC** ile ve **daha düşük bir bit hızında** da oluşup oluşmadığı.
5. Formdaki çift bağlantı, diğer Bluetooth bağdaştırıcıları ve Wi-Fi sorularına verdiğiniz yanıtlar.
