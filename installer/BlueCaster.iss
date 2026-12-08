; BlueCaster installer (Inno Setup 7.1.0)
; SPDX-License-Identifier: Apache-2.0 OR MIT
;
; Built by installer/build-release.ps1 from the unpacked portable package, so
; both contain the same files:
;   ISCC /DAppVersion=<ver> /DAppVersionNumeric=<x.y.z> /DArch=<x64|arm64>
;        /DPkgDir=<dir> /DOutputDir=<dir> /DOutputBaseFilename=<name>
;        BlueCaster.iss
;
; Until 2.0.x the app was "A2DP Windows Bridge" (A2DPWB). 3.0.0 is BlueCaster,
; with an AppId of its own: the earlier versions are uninstalled first, and
; the app takes their settings over at its first start.
;
; Install:
;   - a running core is closed cleanly (`bluecaster-core.exe --quit`: the
;     stream stops and the adapter is released) and started again after;
;     with no installed copy to ask (a new installation beside a portable or
;     development build), Setup's own copy from {tmp} asks it;
;   - A2DP Windows Bridge 2.0.x of this setup (Inno Setup, AppId OldV2Guid) is
;     uninstalled: its core is asked to exit (`a2dpwb-core.exe --quit` in its
;     folder), then its uninstaller runs silently, which keeps the user data
;     and the adapters on WinUSB (it asks nothing in silent mode). Its folder
;     (%LOCALAPPDATA%\A2DP Windows Bridge) is not reused: BlueCaster goes to
;     %LOCALAPPDATA%\BlueCaster. Its settings folder %APPDATA%\A2DPWB is taken
;     over into %APPDATA%\BlueCaster by the app at its first start;
;   - a running v1 (its mutex A2DPWB_SingleInstance) is asked to exit, and v1
;     (Inno Setup, V1UninstKey) is uninstalled. Its uninstaller removes the
;     program files only: the settings folder %APPDATA%\A2DPWB (profiles,
;     pairings, firmware) stays, and the app takes it over as above;
;   - 2.0.0 to 2.0.2-beta.5 (Tauri's NSIS installer, NsisUninstKey) is
;     uninstalled before the files are installed, with its uninstaller in
;     update mode: the adapters stay on WinUSB, the settings stay. An
;     installation that fails or is cancelled after this leaves nothing
;     installed; running the setup again installs it;
;   - "start with Windows" (HKCU Run, value BlueCaster) is pointed at
;     `bluecaster-core.exe --background` when it was on: also when the old
;     value A2DPWB pointed at a 2.0.x core (it is deleted then) or at v1 (v1's
;     uninstaller deletes it). An A2DPWB value pointing anywhere else stays;
;   - the old shortcuts ("A2DP Windows Bridge") are deleted, and made again as
;     BlueCaster when the old ones were there;
;   - a new installation asks for the language (AskLanguage, preselected from
;     the language chosen for 2.0.x, else from the Windows display language);
;     an update of this installation uses the one chosen before without asking
;     (UsePreviousLanguage), and so do /SILENT, /VERYSILENT, /P and /LANG=.
;     Setup writes it to HKCU\Software\BlueCaster, value SetupLanguage, where
;     the core takes its language from while the settings have none
;     (settings.rs, default_language); 2.0.x's HKCU\Software\A2DPWB goes;
;   - an update (of this installation, of 2.0.x, of the NSIS one or of v1)
;     says so on the wizard's title and pages (UpdateWording);
;   - the service add-on (keyboards and mice, developer mode: its own copy of
;     the core under Program Files\BlueCaster Service, registered as the
;     service BlueCaster by `bluecaster-core.exe --service-setup`) is not
;     Setup's: Setup never elevates and never touches it. Its processes run
;     from that folder, so neither --quit (this user's pipe; the service's
;     core is in session 0, its mutex out of reach) nor Restart Manager (only
;     what uses this folder's files) reaches them; the window, which is this
;     folder's, is closed by Restart Manager. The service's copy is then
;     older than the app, which asks for the update itself.
; Uninstall: a page of the uninstall wizard asks whether the adapters BlueCaster
; put on WinUSB go back to Windows (one UAC prompt) and whether
; %APPDATA%\BlueCaster (settings, codecs, pairings, firmware) and what the
; WebView2 window of 3.0.4 and earlier left
; (%LOCALAPPDATA%\io.github.seiyafunaokajp.bluecaster) are deleted,
; both on by default (InitializeUninstallProgressForm), with what 2.0.x may
; have left of them (%APPDATA%\A2DPWB, %LOCALAPPDATA%\io.github.seiyafunaokajp.a2dpwb);
; the core is closed; the Run value is removed when it points at this
; installation. The same page offers to remove VB-CABLE and the Hi-Fi Cable
; (VB-Audio's virtual audio drivers), each only when installed and off by
; default (other apps may use them): VB-Audio's own setup runs elevated and
; without its window, followed by a scan for hardware changes in the same
; elevated step (bluecaster-driver remove-cable, RemoveCables). Windows is
; offered a restart only when a removed cable's output is still in its list.
; With the service add-on installed (its key under
; HKLM\SYSTEM\CurrentControlSet\Services, readable without elevation), the
; page offers to remove it, on by default (RemoveService): first of all, as
; the service holds the adapter and the cables' capture,
; `bluecaster-core.exe --service-setup remove` runs elevated (one UAC
; prompt), with --remove-data when the user data goes too. A declined prompt
; or a failure stops the uninstall before anything is removed: a service
; without its app would keep the adapter and keep running as SYSTEM. A
; silent uninstall removes it only when it runs elevated already, and
; stops otherwise (no prompt in silent mode).
;
; Kept only for the step from 2.0.x (OldV2*, NsisUninstKey, V1*, OldCoreMutex,
; OldAppMutex, OldRunValue, OldLanguageKey, the [InstallDelete] of the old
; shortcuts, the A2DPWB data folders on uninstall): they can go 6 to 12 months
; after 3.0.0, once nobody updates from 2.0.x any more.
;
; Command line, besides Inno Setup's own (/SILENT, /VERYSILENT, /DIR=, ...):
;   /UPDATE  the in-app update (app/src/crates/ui-host/src/update.rs, with
;            /SILENT /NORESTART; 3.0.4 and earlier: tauri-plugin-updater,
;            the same arguments): starts bluecaster.exe again when done;
;   /P       NSIS's passive mode, which the updater of 2.0.2-beta.5 and
;            earlier passes: no pages, only the progress (like /SILENT);
;   /KEEPV1  leaves an installed v1, a running v1 and the Run value alone
;            (testing v2 beside an installed v1; both use the same settings
;            folder). The core still replaces v1 when it starts: it asks a
;            running v1 to exit and takes over v1's Run value (resident.rs,
;            refresh_autostart).
;
; Saved as UTF-8 with a BOM (the messages below).

#if Ver != EncodeVer(7, 1, 0)
  #error Inno Setup 7.1.0 is required (installer/README.md)
#endif
#ifndef AppVersion
  #error AppVersion is not defined
#endif
#ifndef AppVersionNumeric
  #define AppVersionNumeric AppVersion
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef PkgDir
  #error PkgDir is not defined
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif
#ifndef OutputBaseFilename
  #define OutputBaseFilename "BlueCaster-" + AppVersion + "-setup"
#endif

#define AppName "BlueCaster"
#define AppExe "bluecaster.exe"
#define CoreExe "bluecaster-core.exe"
#define DriverExe "bluecaster-driver.exe"
; The window's identifier (ui-host single_instance::IDENTIFIER, Tauri's
; identifier up to 3.0.4): the windows' notifications and taskbar button
; belong to the shortcut with this AppUserModelID
#define AppUserModelId "io.github.seiyafunaokajp.bluecaster"
; The same identifier: the WebView2 window of 3.0.4 and earlier kept its data
; in %LOCALAPPDATA%\<this> (removed with the user data on uninstall)
#define AppIdentifier "io.github.seiyafunaokajp.bluecaster"
; AppId without its braces (BlueCaster 3.0.0 and later; 2.0.x's is OldV2Guid)
#define AppGuid "C7A109ED-F618-4214-8186-E4472C3BDD10"
#define RepoUrl "https://github.com/SeiyaFunaokaJP/BlueCaster"

[Setup]
; Never change AppId: it ties updates and the uninstaller to earlier installs.
; It changed once, at 3.0.0 (the rename to BlueCaster: a new name, folder and
; Apps entry): A2DP Windows Bridge 2.0.x has {DE4C0AE2-...} (OldV2Guid), which
; this setup uninstalls; v1 has {4D8EA889-0FE6-4753-A25F-2C1A3E4BF658}
; (V1UninstKey).
AppId={{{#AppGuid}}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Seiya Funaoka
AppPublisherURL={#RepoUrl}
AppSupportURL={#RepoUrl}/issues
AppUpdatesURL={#RepoUrl}/releases
AppCopyright=Copyright (c) Seiya Funaoka. Apache-2.0 OR MIT.
VersionInfoVersion={#AppVersionNumeric}
VersionInfoProductTextVersion={#AppVersion}
; For the current user only (no administrator rights): an installation for
; all users would ask for them at every update
PrivilegesRequired=lowest
; An update of this installation keeps its folder (UsePreviousAppDir); the
; folder of 2.0.x is not reused (DefaultDir)
DefaultDirName={code:DefaultDir}
; A Start Menu folder, offered as a task beside the desktop shortcut on one
; page (issue #86: a page of its own for each was one too many); its
; folder name is not asked
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
MinVersion=10.0
; Ends what still runs from the folder after the core's --quit (the
; window, which exits on the core's Bye); the core is started again in [Run]
CloseApplications=yes
RestartApplications=no
LicenseFile={#PkgDir}\licenses\bluecaster\LICENSE
SetupIconFile=..\app\resources\app.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
; Setup's own Select Language dialog would also ask at every update (it
; comes before any script): AskLanguage asks a new installation instead. An
; update takes the previous one's language (UsePreviousLanguage).
ShowLanguageDialog=no
UsePreviousLanguage=yes
Compression=lzma2/max
SolidCompression=yes
; %TEMP%\Setup Log <date> #<n>.txt, for reports of failed installs
SetupLogging=yes
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
en.OtherRunning=BlueCaster or A2DP Windows Bridge is still running (v1, or a copy that Setup could not close). Exit it (right-click its tray icon > Exit), then click Retry.%n%nCancel stops the installation.
ja.OtherRunning=BlueCaster または A2DP Windows Bridge（v1、またはセットアップが終了できなかったもの）が起動しています。タスクトレイのアイコンを右クリックして「終了」を選んでから、「再試行」を押してください。%n%n「キャンセル」でインストールを中止します。
de.OtherRunning=BlueCaster oder A2DP Windows Bridge läuft noch (v1 oder eine Kopie, die Setup nicht beenden konnte). Beenden Sie es (Rechtsklick auf das Taskleistensymbol > Beenden) und klicken Sie dann auf Wiederholen.%n%nAbbrechen beendet die Installation.
fr.OtherRunning=BlueCaster ou A2DP Windows Bridge est encore en cours d'exécution (v1, ou une copie que l'installation n'a pas pu fermer). Quittez-le (clic droit sur son icône dans la zone de notification > Quitter), puis cliquez sur Réessayer.%n%nAnnuler arrête l'installation.
es.OtherRunning=BlueCaster o A2DP Windows Bridge sigue en ejecución (v1, o una copia que el instalador no pudo cerrar). Ciérrelo (clic derecho en su icono de la bandeja > Salir) y pulse Reintentar.%n%nCancelar detiene la instalación.
ko.OtherRunning=BlueCaster 또는 A2DP Windows Bridge(v1 또는 설치 프로그램이 종료하지 못한 프로그램)가 실행 중입니다. 트레이 아이콘을 마우스 오른쪽 버튼으로 클릭하고 [종료]를 선택한 다음 [다시 시도]를 누르세요.%n%n[취소]를 누르면 설치를 중단합니다.
zhcn.OtherRunning=BlueCaster 或 A2DP Windows Bridge 仍在运行（v1，或安装程序无法关闭的副本）。请右键单击其托盘图标并选择“退出”，然后单击“重试”。%n%n单击“取消”将停止安装。
zhtw.OtherRunning=BlueCaster 或 A2DP Windows Bridge 仍在執行（v1，或安裝程式無法關閉的副本）。請以滑鼠右鍵按一下其系統匣圖示並選擇「結束」，然後按一下「重試」。%n%n按一下「取消」將停止安裝。
uk.OtherRunning=BlueCaster або A2DP Windows Bridge ще працює (v1 або копія, яку програма встановлення не змогла закрити). Закрийте програму (клацніть правою кнопкою її значок в області сповіщень > «Вийти»), потім натисніть «Повторити».%n%n«Скасувати» зупиняє встановлення.
ru.OtherRunning=BlueCaster или A2DP Windows Bridge всё ещё работает (v1 или копия, которую программа установки не смогла закрыть). Закройте программу (щёлкните правой кнопкой её значок в области уведомлений > «Выход»), затем нажмите «Повтор».%n%n«Отмена» прекращает установку.
tr.OtherRunning=BlueCaster veya A2DP Windows Bridge hâlâ çalışıyor (v1 ya da Kurulum'un kapatamadığı bir kopya). Uygulamayı kapatın (bildirim alanı simgesine sağ tıklayıp Çıkış'ı seçin), ardından Yeniden dene'ye tıklayın.%n%nİptal, kurulumu durdurur.
ptbr.OtherRunning=O BlueCaster ou o A2DP Windows Bridge ainda está em execução (v1, ou uma cópia que o instalador não conseguiu fechar). Feche o programa (clique com o botão direito no ícone na área de notificação > Sair) e clique em Repetir.%n%nClique em Cancelar para interromper a instalação.

en.V1Left=A2DP Windows Bridge v1 could not be uninstalled. You can remove it later in Settings > Apps; your settings, pairings and firmware stay in either case.
ja.V1Left=A2DP Windows Bridge v1 をアンインストールできませんでした。あとで「設定」>「アプリ」から削除できます。設定、ペアリング、ファームウェアはどちらの場合も残ります。
de.V1Left=A2DP Windows Bridge v1 konnte nicht deinstalliert werden. Sie können es später unter Einstellungen > Apps entfernen; Ihre Einstellungen, Kopplungen und Firmware bleiben in jedem Fall erhalten.
fr.V1Left=A2DP Windows Bridge v1 n'a pas pu être désinstallé. Vous pourrez le supprimer plus tard dans Paramètres > Applications ; vos réglages, appairages et firmware sont conservés dans tous les cas.
es.V1Left=No se pudo desinstalar A2DP Windows Bridge v1. Puede quitarlo más tarde en Configuración > Aplicaciones; su configuración, emparejamientos y firmware se conservan en cualquier caso.
ko.V1Left=A2DP Windows Bridge v1을 제거하지 못했습니다. 나중에 [설정] > [앱]에서 제거할 수 있습니다. 설정, 페어링, 펌웨어는 어느 경우에도 유지됩니다.
zhcn.V1Left=无法卸载 A2DP Windows Bridge v1。您可以稍后在“设置”>“应用”中将其删除；无论如何，您的设置、配对和固件都会保留。
zhtw.V1Left=無法解除安裝 A2DP Windows Bridge v1。您可以稍後在「設定」>「應用程式」中將其移除；無論如何，您的設定、配對和韌體都會保留。
uk.V1Left=Не вдалося видалити A2DP Windows Bridge v1. Її можна видалити пізніше в розділі «Параметри» > «Програми»; ваші налаштування, сполучення та мікропрограми збережуться в будь-якому разі.
ru.V1Left=Не удалось удалить A2DP Windows Bridge v1. Её можно удалить позже в разделе «Параметры» > «Приложения»; ваши настройки, сопряжения и прошивки сохранятся в любом случае.
tr.V1Left=A2DP Windows Bridge v1 kaldırılamadı. Uygulamayı daha sonra Ayarlar > Uygulamalar bölümünden kaldırabilirsiniz. Ayarlarınız, eşleştirmeleriniz ve üretici yazılımınız her durumda korunur.
ptbr.V1Left=Não foi possível desinstalar o A2DP Windows Bridge v1. Você pode removê-lo mais tarde em Configurações > Aplicativos. Suas configurações, pareamentos e firmware são mantidos de qualquer forma.

en.V2Left=The previous version, A2DP Windows Bridge 2.0.x, could not be uninstalled. You can remove it later in Settings > Apps; clear "%1" there to keep your settings, pairings and firmware.
ja.V2Left=以前のバージョン（A2DP Windows Bridge 2.0.x）をアンインストールできませんでした。あとで「設定」>「アプリ」から削除できます。設定、ペアリング、ファームウェアを残すには、そのとき「%1」のチェックを外してください。
de.V2Left=Die vorherige Version, A2DP Windows Bridge 2.0.x, konnte nicht deinstalliert werden. Sie können sie später unter Einstellungen > Apps entfernen; deaktivieren Sie dort „%1“, damit Ihre Einstellungen, Kopplungen und Firmware erhalten bleiben.
fr.V2Left=La version précédente, A2DP Windows Bridge 2.0.x, n'a pas pu être désinstallée. Vous pourrez la supprimer plus tard dans Paramètres > Applications ; décochez alors « %1 » pour conserver vos réglages, appairages et firmware.
es.V2Left=No se pudo desinstalar la versión anterior, A2DP Windows Bridge 2.0.x. Puede quitarla más tarde en Configuración > Aplicaciones; desmarque allí «%1» para conservar su configuración, emparejamientos y firmware.
ko.V2Left=이전 버전(A2DP Windows Bridge 2.0.x)을 제거하지 못했습니다. 나중에 [설정] > [앱]에서 제거할 수 있습니다. 설정, 페어링, 펌웨어를 유지하려면 그때 [%1]의 선택을 해제하세요.
zhcn.V2Left=无法卸载以前的版本（A2DP Windows Bridge 2.0.x）。您可以稍后在“设置”>“应用”中将其删除；若要保留您的设置、配对和固件，请在那时取消勾选“%1”。
zhtw.V2Left=無法解除安裝先前的版本（A2DP Windows Bridge 2.0.x）。您可以稍後在「設定」>「應用程式」中將其移除；若要保留您的設定、配對和韌體，請在那時取消勾選「%1」。
uk.V2Left=Не вдалося видалити попередню версію, A2DP Windows Bridge 2.0.x. Її можна видалити пізніше в розділі «Параметри» > «Програми»; щоб зберегти налаштування, сполучення та мікропрограми, зніміть там позначку «%1».
ru.V2Left=Не удалось удалить предыдущую версию, A2DP Windows Bridge 2.0.x. Её можно удалить позже в разделе «Параметры» > «Приложения»; чтобы сохранить настройки, сопряжения и прошивки, снимите там флажок «%1».
tr.V2Left=Önceki sürüm (A2DP Windows Bridge 2.0.x) kaldırılamadı. Bu sürümü daha sonra Ayarlar > Uygulamalar bölümünden kaldırabilirsiniz. Ayarlarınızı, eşleştirmelerinizi ve üretici yazılımınızı korumak için orada "%1" seçeneğinin işaretini kaldırın.
ptbr.V2Left=Não foi possível desinstalar a versão anterior, A2DP Windows Bridge 2.0.x. Você pode removê-la mais tarde em Configurações > Aplicativos. Ao fazer isso, desmarque “%1” para manter suas configurações, pareamentos e firmware.

en.UninstallChoices=Uninstall options
ja.UninstallChoices=アンインストールのオプション
de.UninstallChoices=Deinstallationsoptionen
fr.UninstallChoices=Options de désinstallation
es.UninstallChoices=Opciones de desinstalación
ko.UninstallChoices=제거 옵션
zhcn.UninstallChoices=卸载选项
zhtw.UninstallChoices=解除安裝選項
uk.UninstallChoices=Параметри видалення
ru.UninstallChoices=Параметры удаления
tr.UninstallChoices=Kaldırma seçenekleri
ptbr.UninstallChoices=Opções de desinstalação

en.UninstallChoicesLabel=Choose what is removed together with %1.
ja.UninstallChoicesLabel=%1 と一緒に元に戻すもの、削除するものを選んでください。
de.UninstallChoicesLabel=Wählen Sie, was zusammen mit %1 entfernt wird.
fr.UninstallChoicesLabel=Choisissez ce qui est supprimé avec %1.
es.UninstallChoicesLabel=Elija qué se quita junto con %1.
ko.UninstallChoicesLabel=%1와(과) 함께 제거할 항목을 선택하세요.
zhcn.UninstallChoicesLabel=选择随 %1 一起移除的内容。
zhtw.UninstallChoicesLabel=選擇隨 %1 一起移除的內容。
uk.UninstallChoicesLabel=Виберіть, що видалити разом із %1.
ru.UninstallChoicesLabel=Выберите, что удалить вместе с %1.
tr.UninstallChoicesLabel=%1 ile birlikte nelerin kaldırılacağını seçin.
ptbr.UninstallChoicesLabel=Escolha o que será removido junto com o %1.

en.UninstallButton=&Uninstall
ja.UninstallButton=アンインストール(&U)
de.UninstallButton=&Deinstallieren
fr.UninstallButton=&Désinstaller
es.UninstallButton=&Desinstalar
ko.UninstallButton=제거(&U)
zhcn.UninstallButton=卸载(&U)
zhtw.UninstallButton=解除安裝(&U)
uk.UninstallButton=&Видалити
ru.UninstallButton=&Удалить
tr.UninstallButton=&Kaldır
ptbr.UninstallButton=&Desinstalar

en.RestoreChoice=Restore the original Bluetooth driver
ja.RestoreChoice=元の Bluetooth ドライバーに戻す
de.RestoreChoice=Den ursprünglichen Bluetooth-Treiber wiederherstellen
fr.RestoreChoice=Rétablir le pilote Bluetooth d'origine
es.RestoreChoice=Restaurar el controlador Bluetooth original
ko.RestoreChoice=원래 블루투스 드라이버 복원
zhcn.RestoreChoice=恢复原来的蓝牙驱动程序
zhtw.RestoreChoice=還原原本的藍牙驅動程式
uk.RestoreChoice=Відновити початковий драйвер Bluetooth
ru.RestoreChoice=Восстановить исходный драйвер Bluetooth
tr.RestoreChoice=Orijinal Bluetooth sürücüsünü geri yükle
ptbr.RestoreChoice=Restaurar o driver Bluetooth original

en.RestoreChoiceText=Removes the WinUSB driver and restores the Bluetooth adapter to Windows (administrator access is required).
ja.RestoreChoiceText=WinUSB ドライバーを外し、Bluetooth アダプターを Windows に戻します。Windows が管理者の許可を求めます。
de.RestoreChoiceText=Entfernt den WinUSB-Treiber und gibt den Bluetooth-Adapter an Windows zurück. Windows fragt nach Administratorrechten.
fr.RestoreChoiceText=Retire le pilote WinUSB et rend l'adaptateur Bluetooth à Windows. Windows demande les droits d'administrateur.
es.RestoreChoiceText=Quita el controlador WinUSB y devuelve el adaptador Bluetooth a Windows. Windows pedirá permisos de administrador.
ko.RestoreChoiceText=WinUSB 드라이버를 제거하고 블루투스 어댑터를 Windows에 돌려줍니다. Windows가 관리자 권한을 요청합니다.
zhcn.RestoreChoiceText=移除 WinUSB 驱动程序，将蓝牙适配器还给 Windows。Windows 会请求管理员权限。
zhtw.RestoreChoiceText=移除 WinUSB 驅動程式，將藍牙介面卡交還給 Windows。Windows 會要求系統管理員權限。
uk.RestoreChoiceText=Видаляє драйвер WinUSB і повертає адаптер Bluetooth до Windows (потрібні права адміністратора).
ru.RestoreChoiceText=Удаляет драйвер WinUSB и возвращает адаптер Bluetooth в Windows (требуются права администратора).
tr.RestoreChoiceText=WinUSB sürücüsünü kaldırır ve Bluetooth bağdaştırıcısını Windows'a geri verir (yönetici erişimi gerekir).
ptbr.RestoreChoiceText=Remove o driver WinUSB e devolve o adaptador Bluetooth ao Windows. O Windows pedirá permissão de administrador.

en.RestoreChoiceUnrecordedText=The original driver was not recorded: removes WinUSB from the Bluetooth adapters on it and lets Windows choose their driver (administrator access is required).
ja.RestoreChoiceUnrecordedText=元のドライバーの記録がありません。WinUSB になっている Bluetooth アダプターから WinUSB を外し、ドライバーは Windows が選びます。Windows が管理者の許可を求めます。
de.RestoreChoiceUnrecordedText=Der ursprüngliche Treiber wurde nicht aufgezeichnet: Entfernt WinUSB von den Bluetooth-Adaptern, die es nutzen, und lässt Windows ihren Treiber wählen. Windows fragt nach Administratorrechten.
fr.RestoreChoiceUnrecordedText=Le pilote d'origine n'a pas été enregistré : retire WinUSB des adaptateurs Bluetooth qui l'utilisent et laisse Windows choisir leur pilote. Windows demande les droits d'administrateur.
es.RestoreChoiceUnrecordedText=No se registró el controlador original: quita WinUSB de los adaptadores Bluetooth que lo usan y deja que Windows elija su controlador. Windows pedirá permisos de administrador.
ko.RestoreChoiceUnrecordedText=원래 드라이버 기록이 없습니다. WinUSB를 쓰는 블루투스 어댑터에서 WinUSB를 제거하고 드라이버는 Windows가 선택합니다. Windows가 관리자 권한을 요청합니다.
zhcn.RestoreChoiceUnrecordedText=没有原来驱动程序的记录：从使用 WinUSB 的蓝牙适配器上移除 WinUSB，由 Windows 选择驱动程序。Windows 会请求管理员权限。
zhtw.RestoreChoiceUnrecordedText=沒有原本驅動程式的記錄：從使用 WinUSB 的藍牙介面卡移除 WinUSB，由 Windows 選擇驅動程式。Windows 會要求系統管理員權限。
uk.RestoreChoiceUnrecordedText=Початковий драйвер не записано: видаляє WinUSB з адаптерів Bluetooth, які його використовують, і дає Windows вибрати драйвер (потрібні права адміністратора).
ru.RestoreChoiceUnrecordedText=Исходный драйвер не записан: удаляет WinUSB с адаптеров Bluetooth, которые его используют, и даёт Windows выбрать драйвер (требуются права администратора).
tr.RestoreChoiceUnrecordedText=Orijinal sürücü kaydedilmemiş: WinUSB kullanan Bluetooth bağdaştırıcılarından WinUSB kaldırılır ve sürücüyü Windows seçer (yönetici erişimi gerekir).
ptbr.RestoreChoiceUnrecordedText=O driver original não foi registrado. Remove o WinUSB dos adaptadores Bluetooth que o usam e deixa o Windows escolher o driver. O Windows pedirá permissão de administrador.

en.DeleteChoice=Delete user data
ja.DeleteChoice=ユーザーデータを削除する
de.DeleteChoice=Benutzerdaten löschen
fr.DeleteChoice=Supprimer les données utilisateur
es.DeleteChoice=Eliminar los datos de usuario
ko.DeleteChoice=사용자 데이터 삭제
zhcn.DeleteChoice=删除用户数据
zhtw.DeleteChoice=刪除使用者資料
uk.DeleteChoice=Видалити дані користувача
ru.DeleteChoice=Удалить данные пользователя
tr.DeleteChoice=Kullanıcı verilerini sil
ptbr.DeleteChoice=Excluir dados do usuário

en.DeleteChoiceText=Deletes settings, codecs, device pairings and downloaded firmware (%1).
ja.DeleteChoiceText=設定、コーデック、デバイスのペアリング、ダウンロードしたファームウェアを削除します（%1）。
de.DeleteChoiceText=Löscht Einstellungen, Codecs, Gerätekopplungen und heruntergeladene Firmware (%1).
fr.DeleteChoiceText=Supprime les réglages, les codecs, les appairages des appareils et le firmware téléchargé (%1).
es.DeleteChoiceText=Elimina la configuración, los códecs, los emparejamientos de dispositivos y el firmware descargado (%1).
ko.DeleteChoiceText=설정, 코덱, 기기 페어링, 다운로드한 펌웨어를 삭제합니다(%1).
zhcn.DeleteChoiceText=删除设置、编解码器、设备配对和已下载的固件（%1）。
zhtw.DeleteChoiceText=刪除設定、編解碼器、裝置配對和已下載的韌體（%1）。
uk.DeleteChoiceText=Видаляє налаштування, кодеки, сполучення пристроїв і завантажені мікропрограми (%1).
ru.DeleteChoiceText=Удаляет настройки, кодеки, сопряжения устройств и загруженные прошивки (%1).
tr.DeleteChoiceText=Ayarları, codec'leri, cihaz eşleştirmelerini ve indirilen üretici yazılımını siler (%1).
ptbr.DeleteChoiceText=Exclui configurações, codecs, pareamentos de dispositivos e firmware baixado (%1).

en.RemoveCableChoice=Remove %1
ja.RemoveCableChoice=%1 を削除する
de.RemoveCableChoice=%1 entfernen
fr.RemoveCableChoice=Supprimer %1
es.RemoveCableChoice=Quitar %1
ko.RemoveCableChoice=%1 제거
zhcn.RemoveCableChoice=移除 %1
zhtw.RemoveCableChoice=移除 %1
uk.RemoveCableChoice=Видалити %1
ru.RemoveCableChoice=Удалить %1
tr.RemoveCableChoice=Kaldır: %1
ptbr.RemoveCableChoice=Remover o %1

en.RemoveCableChoiceText=Other apps may use it too. Windows asks for administrator access.
ja.RemoveCableChoiceText=ほかのアプリも使っていることがあります。Windows が管理者の許可を求めます。
de.RemoveCableChoiceText=Andere Apps nutzen es vielleicht auch. Windows fragt nach Administratorrechten.
fr.RemoveCableChoiceText=D'autres applications l'utilisent peut-être aussi. Windows demande les droits d'administrateur.
es.RemoveCableChoiceText=Puede que otras aplicaciones también lo usen. Windows pedirá permisos de administrador.
ko.RemoveCableChoiceText=다른 앱도 사용하고 있을 수 있습니다. Windows가 관리자 권한을 요청합니다.
zhcn.RemoveCableChoiceText=其他应用也可能在使用它。Windows 会请求管理员权限。
zhtw.RemoveCableChoiceText=其他應用程式也可能在使用它。Windows 會要求系統管理員權限。
uk.RemoveCableChoiceText=Ним можуть користуватися й інші програми. Windows запитає права адміністратора.
ru.RemoveCableChoiceText=Им могут пользоваться и другие приложения. Windows запросит права администратора.
tr.RemoveCableChoiceText=Başka uygulamalar da bu sanal kabloyu kullanıyor olabilir. Windows yönetici erişimi ister.
ptbr.RemoveCableChoiceText=Outros aplicativos também podem usá-lo. O Windows pedirá permissão de administrador.

en.RemoveCableFailed=%1 could not be removed. Close the apps that use it, remove it in Settings > Apps, then restart Windows.
ja.RemoveCableFailed=%1 を削除できませんでした。使っているアプリを閉じてから「設定 > アプリ」で削除し、Windows を再起動してください。
de.RemoveCableFailed=%1 konnte nicht entfernt werden. Schließen Sie die Apps, die es nutzen, entfernen Sie es unter Einstellungen > Apps und starten Sie Windows neu.
fr.RemoveCableFailed=Impossible de supprimer %1. Fermez les applications qui l'utilisent, supprimez-le dans Paramètres > Applications, puis redémarrez Windows.
es.RemoveCableFailed=No se pudo quitar %1. Cierre las aplicaciones que lo usan, quítelo en Configuración > Aplicaciones y reinicie Windows.
ko.RemoveCableFailed=%1을(를) 제거하지 못했습니다. 사용 중인 앱을 닫고 설정 > 앱에서 제거한 다음 Windows를 다시 시작하세요.
zhcn.RemoveCableFailed=无法移除 %1。请关闭正在使用它的应用，在“设置 > 应用”中移除它，然后重启 Windows。
zhtw.RemoveCableFailed=無法移除 %1。請關閉正在使用它的應用程式，在「設定 > 應用程式」中移除它，然後重新啟動 Windows。
uk.RemoveCableFailed=Не вдалося видалити %1. Закрийте програми, які ним користуються, видаліть його в розділі «Параметри» > «Програми», потім перезавантажте Windows.
ru.RemoveCableFailed=Не удалось удалить %1. Закройте приложения, которые им пользуются, удалите его в разделе «Параметры» > «Приложения», затем перезагрузите Windows.
tr.RemoveCableFailed=%1 kaldırılamadı. Kabloyu kullanan uygulamaları kapatın, kabloyu Ayarlar > Uygulamalar bölümünden kaldırın, ardından Windows'u yeniden başlatın.
ptbr.RemoveCableFailed=Não foi possível remover o %1. Feche os aplicativos que o usam, remova-o em Configurações > Aplicativos e reinicie o Windows.

; The service add-on (keyboards and mice) on the uninstall page (RemoveService)
en.ServiceChoice=Remove the BlueCaster service
ja.ServiceChoice=BlueCaster サービスを削除する
de.ServiceChoice=BlueCaster-Dienst entfernen
fr.ServiceChoice=Supprimer le service BlueCaster
es.ServiceChoice=Quitar el servicio de BlueCaster
ko.ServiceChoice=BlueCaster 서비스 제거
zhcn.ServiceChoice=移除 BlueCaster 服务
zhtw.ServiceChoice=移除 BlueCaster 服務
uk.ServiceChoice=Видалити службу BlueCaster
ru.ServiceChoice=Удалить службу BlueCaster
tr.ServiceChoice=BlueCaster hizmetini kaldır
ptbr.ServiceChoice=Remover o serviço do BlueCaster

en.ServiceChoiceText=Bluetooth keyboards and mice connected through BlueCaster will stop working. Windows asks for administrator access.
ja.ServiceChoiceText=BlueCaster 経由で接続している Bluetooth キーボードとマウスは使えなくなります。Windows が管理者の許可を求めます。
de.ServiceChoiceText=Über BlueCaster verbundene Bluetooth-Tastaturen und -Mäuse funktionieren dann nicht mehr. Windows fragt nach Administratorrechten.
fr.ServiceChoiceText=Les claviers et souris Bluetooth connectés via BlueCaster cesseront de fonctionner. Windows demande les droits d'administrateur.
es.ServiceChoiceText=Los teclados y ratones Bluetooth conectados a través de BlueCaster dejarán de funcionar. Windows pedirá permisos de administrador.
ko.ServiceChoiceText=BlueCaster로 연결한 블루투스 키보드와 마우스는 더 이상 작동하지 않습니다. Windows가 관리자 권한을 요청합니다.
zhcn.ServiceChoiceText=通过 BlueCaster 连接的蓝牙键盘和鼠标将停止工作。Windows 会请求管理员权限。
zhtw.ServiceChoiceText=透過 BlueCaster 連線的藍牙鍵盤和滑鼠將停止運作。Windows 會要求系統管理員權限。
uk.ServiceChoiceText=Клавіатури й миші Bluetooth, підключені через BlueCaster, перестануть працювати. Windows запитає права адміністратора.
ru.ServiceChoiceText=Клавиатуры и мыши Bluetooth, подключённые через BlueCaster, перестанут работать. Windows запросит права администратора.
tr.ServiceChoiceText=BlueCaster üzerinden bağlanan Bluetooth klavye ve fareler çalışmayı durdurur. Windows yönetici erişimi ister.
ptbr.ServiceChoiceText=Teclados e mouses Bluetooth conectados pelo BlueCaster deixarão de funcionar. O Windows pedirá permissão de administrador.

en.ServiceRemoveFailed=The BlueCaster service could not be removed, so BlueCaster was not uninstalled. Uninstall BlueCaster again and choose Yes when Windows asks for administrator access.
ja.ServiceRemoveFailed=BlueCaster サービスを削除できなかったため、アンインストールを中止しました。何も削除されていません。もう一度アンインストールし、Windows が管理者の許可を求めたら「はい」を選んでください。
de.ServiceRemoveFailed=Der BlueCaster-Dienst konnte nicht entfernt werden. Die Deinstallation wurde deshalb abgebrochen, es wurde nichts entfernt. Deinstallieren Sie BlueCaster erneut, und wählen Sie „Ja“, wenn Windows nach Administratorrechten fragt.
fr.ServiceRemoveFailed=Le service BlueCaster n'a pas pu être supprimé : la désinstallation a été annulée et rien n'a été supprimé. Désinstallez de nouveau BlueCaster et choisissez Oui lorsque Windows demande les droits d'administrateur.
es.ServiceRemoveFailed=No se pudo quitar el servicio de BlueCaster, así que la desinstalación se detuvo y no se quitó nada. Vuelva a desinstalar BlueCaster y elija Sí cuando Windows pida permisos de administrador.
ko.ServiceRemoveFailed=BlueCaster 서비스를 제거하지 못해 BlueCaster 제거를 중단했습니다. 아무것도 제거되지 않았습니다. BlueCaster를 다시 제거하고 Windows가 관리자 권한을 요청하면 [예]를 선택하세요.
zhcn.ServiceRemoveFailed=无法移除 BlueCaster 服务，因此卸载已停止，未移除任何内容。请再次卸载 BlueCaster，并在 Windows 请求管理员权限时选择“是”。
zhtw.ServiceRemoveFailed=無法移除 BlueCaster 服務，因此解除安裝已停止，未移除任何內容。請再次解除安裝 BlueCaster，並在 Windows 要求系統管理員權限時選擇「是」。
uk.ServiceRemoveFailed=Не вдалося видалити службу BlueCaster, тому видалення зупинено й нічого не видалено. Видаліть BlueCaster ще раз і виберіть «Так», коли Windows запитає права адміністратора.
ru.ServiceRemoveFailed=Не удалось удалить службу BlueCaster, поэтому удаление остановлено и ничего не удалено. Удалите BlueCaster ещё раз и выберите «Да», когда Windows запросит права администратора.
tr.ServiceRemoveFailed=BlueCaster hizmeti kaldırılamadığı için BlueCaster kaldırılmadı. BlueCaster'ı yeniden kaldırın ve Windows yönetici erişimi istediğinde Evet'i seçin.
ptbr.ServiceRemoveFailed=Não foi possível remover o serviço do BlueCaster, por isso a desinstalação foi interrompida e nada foi removido. Desinstale o BlueCaster novamente e escolha Sim quando o Windows pedir permissão de administrador.

en.RestoreFailed=The adapter could not be given back to Windows completely: it may be unplugged, or Windows chose WinUSB again. Plug it in, right-click it in Device Manager, choose Uninstall device, then unplug and replug it (see "By hand in Device Manager" in the setup guide).
ja.RestoreFailed=アダプターを Windows に戻しきれませんでした。アダプターが抜かれているか、Windows がまた WinUSB を選んだ可能性があります。アダプターを挿した状態でデバイス マネージャーを開き、アダプターを右クリックして「デバイスのアンインストール」を選んでから、抜いて挿し直してください（セットアップガイドの「デバイス マネージャーで手動で行う」を参照）。
de.RestoreFailed=Der Adapter konnte nicht vollständig an Windows zurückgegeben werden: Er ist vielleicht nicht eingesteckt, oder Windows hat wieder WinUSB gewählt. Stecken Sie ihn ein, klicken Sie im Geräte-Manager mit der rechten Maustaste darauf, wählen Sie Gerät deinstallieren, und stecken Sie ihn dann aus und wieder ein (siehe „Von Hand im Geräte-Manager“ in der Einrichtungsanleitung).
fr.RestoreFailed=L'adaptateur n'a pas pu être entièrement rendu à Windows : il est peut-être débranché, ou Windows a de nouveau choisi WinUSB. Branchez-le, faites un clic droit dessus dans le Gestionnaire de périphériques, choisissez Désinstaller l'appareil, puis débranchez-le et rebranchez-le (voir « À la main dans le Gestionnaire de périphériques » dans le guide d'installation).
es.RestoreFailed=No se pudo devolver el adaptador a Windows por completo: puede que esté desconectado, o que Windows haya vuelto a elegir WinUSB. Conéctelo, haga clic derecho en él en el Administrador de dispositivos, elija Desinstalar el dispositivo y después desconéctelo y vuelva a conectarlo (consulte «A mano en el Administrador de dispositivos» en la guía de configuración).
ko.RestoreFailed=어댑터를 Windows에 완전히 돌려주지 못했습니다. 어댑터가 분리되었거나 Windows가 다시 WinUSB를 선택했을 수 있습니다. 어댑터를 꽂은 상태에서 장치 관리자를 열고 어댑터를 마우스 오른쪽 버튼으로 클릭한 다음 [디바이스 제거]를 선택하고, 어댑터를 뽑았다가 다시 꽂으세요(설정 가이드의 '장치 관리자에서 직접 하기' 참조).
zhcn.RestoreFailed=未能将适配器完全还给 Windows：适配器可能已拔出，或 Windows 再次选择了 WinUSB。请插入适配器，在设备管理器中右键单击它，选择“卸载设备”，然后拔出并重新插入（参见设置指南中的“在设备管理器中手动操作”）。
zhtw.RestoreFailed=無法將介面卡完全交還給 Windows：介面卡可能已拔除，或 Windows 再次選擇了 WinUSB。請插入介面卡，在裝置管理員中以滑鼠右鍵按一下它，選擇「解除安裝裝置」，然後拔除並重新插入（請參閱設定指南中的「在裝置管理員中手動操作」）。
uk.RestoreFailed=Не вдалося повністю повернути адаптер до Windows: можливо, його від'єднано або Windows знову вибрала WinUSB. Під'єднайте адаптер, клацніть його правою кнопкою в диспетчері пристроїв, виберіть «Видалити пристрій», потім від'єднайте й під'єднайте його знову (див. «Вручну в диспетчері пристроїв» у посібнику з налаштування).
ru.RestoreFailed=Не удалось полностью вернуть адаптер в Windows: возможно, он отключён или Windows снова выбрала WinUSB. Подключите адаптер, щёлкните его правой кнопкой в диспетчере устройств, выберите «Удалить устройство», затем отключите и снова подключите его (см. «Вручную в диспетчере устройств» в руководстве по настройке).
tr.RestoreFailed=Bağdaştırıcı Windows'a tamamen geri verilemedi: bağdaştırıcı takılı olmayabilir veya Windows yeniden WinUSB'yi seçmiş olabilir. Bağdaştırıcıyı takın, Aygıt Yöneticisi'nde sağ tıklayıp Cihazı kaldır'ı seçin, ardından çıkarıp yeniden takın (kurulum kılavuzundaki "Aygıt Yöneticisi'nde el ile" bölümüne bakın).
ptbr.RestoreFailed=Não foi possível devolver o adaptador totalmente ao Windows. O adaptador pode estar desconectado, ou o Windows escolheu o WinUSB de novo. Conecte o adaptador, clique nele com o botão direito no Gerenciador de Dispositivos e escolha Desinstalar dispositivo. Depois, desconecte e reconecte o adaptador (consulte “Manualmente no Gerenciador de Dispositivos” no guia de configuração).

; The Start Menu task, beside Setup's own CreateDesktopIcon (worded as each
; language's CreateDesktopIcon)
en.CreateStartMenuIcon=Create a &Start Menu shortcut
ja.CreateStartMenuIcon=スタートメニューにアイコンを作成する(&S)
de.CreateStartMenuIcon=&Startmenü-Symbol erstellen
fr.CreateStartMenuIcon=Créer une icône dans le menu &Démarrer
es.CreateStartMenuIcon=Crear un acceso directo en el menú &Inicio
ko.CreateStartMenuIcon=시작 메뉴에 바로 가기 만들기(&S)
zhcn.CreateStartMenuIcon=创建开始菜单快捷方式(&S)
zhtw.CreateStartMenuIcon=建立開始功能表圖示(&S)
uk.CreateStartMenuIcon=Створити ярлик у меню «&Пуск»
ru.CreateStartMenuIcon=Создать ярлык в меню «&Пуск»
tr.CreateStartMenuIcon=&Başlat menüsü kısayolu oluştur
ptbr.CreateStartMenuIcon=Criar um atalho no &Menu Iniciar

; The app's language code (app/lang, settings.rs LANGUAGES) of each one
en.AppLanguage=en
ja.AppLanguage=ja
de.AppLanguage=de
fr.AppLanguage=fr
es.AppLanguage=es
ko.AppLanguage=ko
zhcn.AppLanguage=zh-CN
zhtw.AppLanguage=zh-TW
uk.AppLanguage=uk
ru.AppLanguage=ru
tr.AppLanguage=tr
ptbr.AppLanguage=pt-BR

; The Ready page, when an earlier version is uninstalled first (ReadyNote)
en.OldVersionsText=Setup first uninstalls the earlier versions found on this PC (%1). Your settings, device pairings and firmware are kept.
ja.OldVersionsText=セットアップは最初に、この PC にある以前のバージョン（%1）をアンインストールします。設定、デバイスのペアリング、ファームウェアはそのまま残ります。
de.OldVersionsText=Setup deinstalliert zuerst die früheren Versionen auf diesem PC (%1). Ihre Einstellungen, Gerätekopplungen und Firmware bleiben erhalten.
fr.OldVersionsText=L'installation désinstalle d'abord les versions précédentes trouvées sur ce PC (%1). Vos réglages, appairages et firmware sont conservés.
es.OldVersionsText=El instalador desinstala primero las versiones anteriores que hay en este equipo (%1). Su configuración, emparejamientos y firmware se conservan.
ko.OldVersionsText=설치 프로그램은 먼저 이 PC에 있는 이전 버전(%1)을 제거합니다. 설정, 기기 페어링, 펌웨어는 그대로 유지됩니다.
zhcn.OldVersionsText=安装程序会先卸载此电脑上的早期版本（%1）。您的设置、设备配对和固件都会保留。
zhtw.OldVersionsText=安裝程式會先解除安裝此電腦上的舊版本（%1）。您的設定、裝置配對和韌體都會保留。
uk.OldVersionsText=Спочатку програма встановлення видалить попередні версії, знайдені на цьому ПК (%1). Ваші налаштування, сполучення пристроїв і мікропрограми збережуться.
ru.OldVersionsText=Сначала программа установки удалит предыдущие версии, найденные на этом ПК (%1). Ваши настройки, сопряжения устройств и прошивки сохранятся.
tr.OldVersionsText=Kurulum önce bu bilgisayarda bulunan eski sürümleri kaldırır (%1). Ayarlarınız, cihaz eşleştirmeleriniz ve üretici yazılımınız korunur.
ptbr.OldVersionsText=Primeiro, o instalador desinstala as versões anteriores encontradas neste computador (%1). Suas configurações, pareamentos de dispositivos e firmware são mantidos.

en.OldV1=A2DP Windows Bridge v1
ja.OldV1=A2DP Windows Bridge v1
de.OldV1=A2DP Windows Bridge v1
fr.OldV1=A2DP Windows Bridge v1
es.OldV1=A2DP Windows Bridge v1
ko.OldV1=A2DP Windows Bridge v1
zhcn.OldV1=A2DP Windows Bridge v1
zhtw.OldV1=A2DP Windows Bridge v1
uk.OldV1=A2DP Windows Bridge v1
ru.OldV1=A2DP Windows Bridge v1
tr.OldV1=A2DP Windows Bridge v1
ptbr.OldV1=A2DP Windows Bridge v1

en.OldNsis=A2DP Windows Bridge 2.0.0 to 2.0.2-beta.5
ja.OldNsis=A2DP Windows Bridge 2.0.0 から 2.0.2-beta.5 まで
de.OldNsis=A2DP Windows Bridge 2.0.0 bis 2.0.2-beta.5
fr.OldNsis=A2DP Windows Bridge 2.0.0 à 2.0.2-beta.5
es.OldNsis=A2DP Windows Bridge 2.0.0 a 2.0.2-beta.5
ko.OldNsis=A2DP Windows Bridge 2.0.0~2.0.2-beta.5
zhcn.OldNsis=A2DP Windows Bridge 2.0.0 至 2.0.2-beta.5
zhtw.OldNsis=A2DP Windows Bridge 2.0.0 至 2.0.2-beta.5
uk.OldNsis=A2DP Windows Bridge від 2.0.0 до 2.0.2-beta.5
ru.OldNsis=A2DP Windows Bridge с 2.0.0 по 2.0.2-beta.5
tr.OldNsis=A2DP Windows Bridge 2.0.0 - 2.0.2-beta.5
ptbr.OldNsis=A2DP Windows Bridge 2.0.0 a 2.0.2-beta.5

en.OldV2=A2DP Windows Bridge 2.0.x
ja.OldV2=A2DP Windows Bridge 2.0.x
de.OldV2=A2DP Windows Bridge 2.0.x
fr.OldV2=A2DP Windows Bridge 2.0.x
es.OldV2=A2DP Windows Bridge 2.0.x
ko.OldV2=A2DP Windows Bridge 2.0.x
zhcn.OldV2=A2DP Windows Bridge 2.0.x
zhtw.OldV2=A2DP Windows Bridge 2.0.x
uk.OldV2=A2DP Windows Bridge 2.0.x
ru.OldV2=A2DP Windows Bridge 2.0.x
tr.OldV2=A2DP Windows Bridge 2.0.x
ptbr.OldV2=A2DP Windows Bridge 2.0.x

en.OldSep=,%_
ja.OldSep=、
de.OldSep=,%_
fr.OldSep=,%_
es.OldSep=,%_
ko.OldSep=,%_
zhcn.OldSep=、
zhtw.OldSep=、
uk.OldSep=,%_
ru.OldSep=,%_
tr.OldSep=,%_
ptbr.OldSep=,%_

; An update's wording (UpdateWording), in place of Setup's installation messages
en.UpdateTitle=Update - %1
ja.UpdateTitle=アップデート - %1
de.UpdateTitle=Update - %1
fr.UpdateTitle=Mise à jour - %1
es.UpdateTitle=Actualización - %1
ko.UpdateTitle=업데이트 - %1
zhcn.UpdateTitle=更新 - %1
zhtw.UpdateTitle=更新 - %1
uk.UpdateTitle=Оновлення — %1
ru.UpdateTitle=Обновление — %1
tr.UpdateTitle=Güncelleştirme - %1
ptbr.UpdateTitle=Atualização - %1

en.UpdateButton=&Update
ja.UpdateButton=アップデート(&U)
de.UpdateButton=&Aktualisieren
fr.UpdateButton=&Mettre à jour
es.UpdateButton=&Actualizar
ko.UpdateButton=업데이트(&U)
zhcn.UpdateButton=更新(&U)
zhtw.UpdateButton=更新(&U)
uk.UpdateButton=&Оновити
ru.UpdateButton=&Обновить
tr.UpdateButton=&Güncelleştir
ptbr.UpdateButton=&Atualizar

en.UpdateReady=Ready to Update
ja.UpdateReady=アップデート準備完了
de.UpdateReady=Bereit zum Aktualisieren
fr.UpdateReady=Prêt à mettre à jour
es.UpdateReady=Listo para actualizar
ko.UpdateReady=업데이트 준비 완료
zhcn.UpdateReady=准备更新
zhtw.UpdateReady=準備更新
uk.UpdateReady=Усе готово до оновлення
ru.UpdateReady=Всё готово к обновлению
tr.UpdateReady=Güncelleştirmeye hazır
ptbr.UpdateReady=Pronto para Atualizar

en.UpdateReadyLabel1=Setup is now ready to begin updating %1 on your computer.
ja.UpdateReadyLabel1=%1 のアップデートを開始する準備ができました。
de.UpdateReadyLabel1=Das Setup ist jetzt bereit, %1 auf Ihrem Computer zu aktualisieren.
fr.UpdateReadyLabel1=L'assistant est prêt à mettre à jour %1 sur votre ordinateur.
es.UpdateReadyLabel1=El programa de instalación está listo para actualizar %1 en su equipo.
ko.UpdateReadyLabel1=이제 이 컴퓨터의 %1 업데이트를 시작할 준비가 되었습니다.
zhcn.UpdateReadyLabel1=安装程序现在准备开始更新您电脑上的 %1。
zhtw.UpdateReadyLabel1=安裝程式現在準備開始更新您電腦上的 %1。
uk.UpdateReadyLabel1=Програма готова розпочати оновлення %1 на вашому комп'ютері.
ru.UpdateReadyLabel1=Программа установки готова начать обновление %1 на вашем компьютере.
tr.UpdateReadyLabel1=Kurulum, bilgisayarınızdaki %1 uygulamasını güncelleştirmeye hazır.
ptbr.UpdateReadyLabel1=O instalador está pronto para começar a atualizar o %1 no seu computador.

en.UpdateReadyLabel2=Click Update to continue with the update, or click Back if you want to review or change any settings.
ja.UpdateReadyLabel2=アップデートを続行するには「アップデート」を、設定を確認または変更するには「戻る」をクリックしてください。
de.UpdateReadyLabel2=Klicken Sie auf „Aktualisieren“, um mit der Aktualisierung fortzufahren, oder auf „Zurück“, um Ihre Einstellungen zu überprüfen oder zu ändern.
fr.UpdateReadyLabel2=Cliquez sur Mettre à jour pour procéder à la mise à jour, ou sur Précédent pour revoir ou modifier une option.
es.UpdateReadyLabel2=Haga clic en Actualizar para continuar con la actualización o en Atrás para revisar o cambiar alguna configuración.
ko.UpdateReadyLabel2=업데이트를 계속하려면 [업데이트]를, 설정을 확인하거나 변경하려면 [뒤로]를 클릭하세요.
zhcn.UpdateReadyLabel2=单击“更新”继续更新，或单击“上一步”查看或更改设置。
zhtw.UpdateReadyLabel2=按一下「更新」繼續更新，或按一下「上一步」檢視或變更設定。
uk.UpdateReadyLabel2=Натисніть «Оновити» для продовження оновлення, або «Назад», якщо ви бажаєте переглянути або змінити налаштування.
ru.UpdateReadyLabel2=Нажмите «Обновить», чтобы продолжить, или «Назад», если вы хотите просмотреть или изменить настройки.
tr.UpdateReadyLabel2=Güncelleştirmeye devam etmek için Güncelleştir'e, ayarları gözden geçirmek veya değiştirmek için Geri'ye tıklayın.
ptbr.UpdateReadyLabel2=Clique em Atualizar para continuar com a atualização ou clique em Voltar se quiser revisar ou alterar alguma configuração.

en.UpdatePreparing=Preparing to Update
ja.UpdatePreparing=アップデートの準備中
de.UpdatePreparing=Vorbereitung der Aktualisierung
fr.UpdatePreparing=Préparation de la mise à jour
es.UpdatePreparing=Preparándose para actualizar
ko.UpdatePreparing=업데이트 준비 중
zhcn.UpdatePreparing=正在准备更新
zhtw.UpdatePreparing=正在準備更新
uk.UpdatePreparing=Підготовка до оновлення
ru.UpdatePreparing=Подготовка к обновлению
tr.UpdatePreparing=Güncelleştirme hazırlanıyor
ptbr.UpdatePreparing=Preparando para Atualizar

en.UpdatePreparingDesc=Setup is preparing to update %1 on your computer.
ja.UpdatePreparingDesc=%1 をアップデートする準備をしています。
de.UpdatePreparingDesc=Das Setup bereitet die Aktualisierung von %1 auf Ihrem Computer vor.
fr.UpdatePreparingDesc=L'assistant prépare la mise à jour de %1 sur votre ordinateur.
es.UpdatePreparingDesc=El programa de instalación se está preparando para actualizar %1 en su equipo.
ko.UpdatePreparingDesc=이 컴퓨터의 %1을(를) 업데이트할 준비를 하고 있습니다.
zhcn.UpdatePreparingDesc=安装程序正在准备更新您电脑上的 %1。
zhtw.UpdatePreparingDesc=安裝程式正在準備更新您電腦上的 %1。
uk.UpdatePreparingDesc=Програма встановлення готується до оновлення %1 на вашому комп'ютері.
ru.UpdatePreparingDesc=Программа установки подготавливается к обновлению %1 на вашем компьютере.
tr.UpdatePreparingDesc=Kurulum, bilgisayarınızdaki %1 uygulamasını güncelleştirmeye hazırlanıyor.
ptbr.UpdatePreparingDesc=O instalador está se preparando para atualizar o %1 no seu computador.

en.UpdateInstalling=Updating
ja.UpdateInstalling=アップデート中
de.UpdateInstalling=Aktualisieren
fr.UpdateInstalling=Mise à jour en cours
es.UpdateInstalling=Actualizando
ko.UpdateInstalling=업데이트 중
zhcn.UpdateInstalling=正在更新
zhtw.UpdateInstalling=正在更新
uk.UpdateInstalling=Оновлення
ru.UpdateInstalling=Обновление
tr.UpdateInstalling=Güncelleştiriliyor
ptbr.UpdateInstalling=Atualizando

en.UpdateInstallingLabel=Please wait while Setup updates %1 on your computer.
ja.UpdateInstallingLabel=%1 をアップデートしています。しばらくお待ちください。
de.UpdateInstallingLabel=Bitte warten Sie, während %1 auf Ihrem Computer aktualisiert wird.
fr.UpdateInstallingLabel=Veuillez patienter pendant que l'assistant met à jour %1 sur votre ordinateur.
es.UpdateInstallingLabel=Espere mientras se actualiza %1 en su equipo.
ko.UpdateInstallingLabel=이 컴퓨터의 %1을(를) 업데이트하는 동안 잠시 기다려 주세요.
zhcn.UpdateInstallingLabel=安装程序正在更新您电脑上的 %1，请稍候。
zhtw.UpdateInstallingLabel=安裝程式正在更新您電腦上的 %1，請稍候。
uk.UpdateInstallingLabel=Будь ласка, зачекайте, поки %1 оновиться на вашому комп'ютері.
ru.UpdateInstallingLabel=Пожалуйста, подождите, пока %1 обновится на вашем компьютере.
tr.UpdateInstallingLabel=Kurulum bilgisayarınızdaki %1 uygulamasını güncelleştirirken lütfen bekleyin.
ptbr.UpdateInstallingLabel=Aguarde enquanto o instalador atualiza o %1 no seu computador.

en.UpdateFinishedHeading=%1 has been updated
ja.UpdateFinishedHeading=%1 のアップデートが完了しました
de.UpdateFinishedHeading=%1 wurde aktualisiert
fr.UpdateFinishedHeading=%1 a été mis à jour
es.UpdateFinishedHeading=%1 se ha actualizado
ko.UpdateFinishedHeading=%1 업데이트 완료
zhcn.UpdateFinishedHeading=%1 已更新
zhtw.UpdateFinishedHeading=%1 已更新
uk.UpdateFinishedHeading=%1 оновлено
ru.UpdateFinishedHeading=Программа %1 обновлена
tr.UpdateFinishedHeading=%1 güncelleştirildi
ptbr.UpdateFinishedHeading=O %1 foi atualizado

en.UpdateFinishedLabel=Setup has finished updating %1 on your computer to version %2.
ja.UpdateFinishedLabel=%1 をバージョン %2 にアップデートしました。
de.UpdateFinishedLabel=Das Setup hat %1 auf Ihrem Computer auf Version %2 aktualisiert.
fr.UpdateFinishedLabel=L'assistant a mis à jour %1 vers la version %2 sur votre ordinateur.
es.UpdateFinishedLabel=El programa de instalación ha actualizado %1 a la versión %2 en su equipo.
ko.UpdateFinishedLabel=이 컴퓨터의 %1을(를) 버전 %2(으)로 업데이트했습니다.
zhcn.UpdateFinishedLabel=安装程序已将您电脑上的 %1 更新到版本 %2。
zhtw.UpdateFinishedLabel=安裝程式已將您電腦上的 %1 更新至版本 %2。
uk.UpdateFinishedLabel=Оновлення %1 на вашому комп'ютері до версії %2 завершено.
ru.UpdateFinishedLabel=Программа %1 на вашем компьютере обновлена до версии %2.
tr.UpdateFinishedLabel=Kurulum, bilgisayarınızdaki %1 uygulamasını %2 sürümüne güncelleştirdi.
ptbr.UpdateFinishedLabel=O instalador terminou de atualizar o %1 no seu computador para a versão %2.

[Tasks]
; Both checked; an update keeps the previous choice (UsePreviousTasks), an
; update from before the Start Menu task gets it checked
Name: "startmenuicon"; Description: "{cm:CreateStartMenuIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Dirs]
; Left by the NSIS installer's uninstaller when it was not empty: the
; uninstaller removes only the folders Setup created, unless told otherwise
Name: "{app}"; Flags: uninsalwaysuninstall
Name: "{app}\licenses"; Flags: uninsalwaysuninstall

[Files]
Source: "{#PkgDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
; The shortcuts of A2DP Windows Bridge 2.0.x, made again under BlueCaster's
; name (WantDesktopIcon; the Start Menu task): the Start Menu shortcut of
; the NSIS installer and 2.0.2-beta.6, outside a folder; the Start Menu
; folder of 2.0.2-beta.7 and later (DefaultGroupName was the AppName: the
; program and its uninstaller); the desktop shortcut. 2.0.x's uninstaller
; removes its own; these are what the NSIS one keeps and what a failed
; uninstall leaves.
Type: files; Name: "{autoprograms}\A2DP Windows Bridge.lnk"
Type: files; Name: "{autoprograms}\A2DP Windows Bridge\*.lnk"
Type: dirifempty; Name: "{autoprograms}\A2DP Windows Bridge"
Type: files; Name: "{autodesktop}\A2DP Windows Bridge.lnk"
; The Start Menu task turned off in an update: the folder an earlier
; installation made goes
Type: files; Name: "{group}\*.lnk"; Tasks: not startmenuicon
Type: dirifempty; Name: "{group}"; Tasks: not startmenuicon

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "{#AppUserModelId}"; Tasks: startmenuicon
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"; Tasks: startmenuicon
; Kept where there is one: the NSIS installer of 2.0.x always made one, and
; its uninstaller leaves it (also after a failed installation, when the
; setup is run again); 2.0.x's (A2DP Windows Bridge.lnk) is made again here
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "{#AppUserModelId}"; Check: WantDesktopIcon

[Registry]
; The language chosen in Setup, for the core while the settings have none
; (settings.rs, default_language); 2.0.x's HKCU\Software\A2DPWB is deleted
; in CurStepChanged
Root: HKCU; Subkey: "Software\BlueCaster"; ValueType: string; ValueName: "SetupLanguage"; ValueData: "{code:SetupLanguage}"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
; The core (or, after an update, the window) is started in CurStepChanged
; (ssPostInstall), after the Run value and the old registry values are done
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent; Check: not IsUpdate

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValue = 'BlueCaster';
  { Task Manager's Startup tab keeps enabled/disabled per Run value here
    (REG_BINARY, first byte 2 = enabled, 3 = disabled) }
  StartupApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  { This installation's registration (Setup's key for AppId) }
  UninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppGuid}}_is1';
  LanguageKey = 'Software\BlueCaster';
  { A2DP Windows Bridge 2.0.2-beta.6 to 2.0.x (this setup before 3.0.0, with
    its own AppId): uninstalled first. Its core, its Run value, the window's
    mutex (its identifier io.github.seiyafunaokajp.a2dpwb), its language. }
  OldV2Guid = 'DE4C0AE2-6745-4C09-9478-7FA6C48527F4';
  OldV2UninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{DE4C0AE2-6745-4C09-9478-7FA6C48527F4}_is1';
  OldCoreExe = 'a2dpwb-core.exe';
  OldRunValue = 'A2DPWB';
  OldCoreMutex = 'Local\A2DPWB_v2_Core';
  OldAppMutex = 'io.github.seiyafunaokajp.a2dpwb-sim';
  OldLanguageKey = 'Software\A2DPWB';
  V1UninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{4D8EA889-0FE6-4753-A25F-2C1A3E4BF658}_is1';
  V1Mutex = 'A2DPWB_SingleInstance';
  { Tauri's NSIS installer of 2.0.0 to 2.0.2-beta.5 (installer.nsi:
    UNINSTKEY, MANUPRODUCTKEY, whose default value is the folder) }
  NsisUninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\A2DP Windows Bridge';
  NsisManuKey = 'Software\Seiya Funaoka';
  NsisProductKey = 'Software\Seiya Funaoka\A2DP Windows Bridge';
  { The core's (ipc::core_mutex_name, without a BLUECASTER_INSTANCE suffix)
    and the window's (ui-host single_instance.rs: <identifier>-sim, the name
    tauri-plugin-single-instance gave the window of 3.0.4 and earlier), and
    those of 2.0.x }
  CoreMutex = 'Local\BlueCaster_Core';
  AppMutexes = 'Local\BlueCaster_Core,Local\A2DPWB_v2_Core,{#AppUserModelId}-sim,io.github.seiyafunaokajp.a2dpwb-sim';
  { VB-Audio's virtual audio drivers (RemoveCables). VB-CABLE's setup
    registers itself here (64-bit view); the key gone after its removal
    counts as removed. The Hi-Fi Cable comes with ASIO Bridge (its key in the
    32-bit view; its setup puts the Hi-Fi Cable's own setup into
    VB\CABLEHiFi) or on its own (HiFiUninstKey); its device tells whether
    it is installed: a root device whose service runs its driver. Not the
    driver file: its setup removes the device but leaves the file while the
    driver runs, and nothing deletes it at the restart (tested on ASIO
    Bridge's, issue #86). }
  VbCableUninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VB:VBCABLE {87459874-1236-4469}';
  HiFiUninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VB:VBHIFI {87459874-1236-4469}';
  AsioBridgeUninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VB:ASIOBridge {17359A74-1236-5467}';
  HiFiDriverName = 'vbaudio_hfvaio';
  { Windows' audio outputs (CableListed): DeviceState's low bits 1 = active;
    the name of the device the output belongs to }
  RenderKey = 'SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render';
  DeviceNameValue = '{b3f8fa53-0004-438e-9003-51a46e139bfc},6';
  HiFiDeviceName = 'vb-audio hi-fi cable';
  VbCableDeviceName = 'vb-audio virtual cable';
  RootMediaKey = 'SYSTEM\CurrentControlSet\Enum\ROOT\MEDIA';
  ServicesKey = 'SYSTEM\CurrentControlSet\Services\';
  { The service add-on (ipc::access::SERVICE_NAME; its folder under
    Program Files, ipc::service_state::SERVICE_FOLDER_NAME) }
  ServiceName = 'BlueCaster';
  ServiceFolderName = 'BlueCaster Service';
  { Remove without a window: VB-CABLE's setup as community packages run it
    (BlueCaster installs it with -i -h); the Hi-Fi Cable's own setup with the
    arguments ASIO Bridge's setup passes it to remove it; ASIO Bridge's
    setup itself (the package: both go, with their entries in Windows'
    installed apps, issue #86) with its own }
  VbCableRemoveParams = '-u -h';
  HiFiRemoveParams = '-h -u -H';
  HiFiPackageRemoveParams = '-r -h -u';

var
  UpdateMode, PassiveMode, KeepV1, CoreWasRunning, RunWasSet, HadDesktopIcon, DeleteData, RestoreChosen, RestoreUnrecorded: Boolean;
  { The setups of the cables chosen on the uninstall page; whether Windows
    needs a restart after removing one (UninstallNeedRestart) }
  VbCableSetup, HiFiSetup: String;
  CableRestart: Boolean;
  { The service add-on goes with the app (the uninstall page's choice;
    in silent mode whenever it is installed) }
  RemoveServiceChosen, ServiceFound: Boolean;
  { Setup replaces an installation: this one, 2.0.x (Inno Setup or NSIS) or v1 }
  IsUpgrade: Boolean;
  { An earlier version is uninstalled first: v1, the NSIS one of 2.0.x,
    2.0.x of this setup (OldV2Guid) }
  OldV1, OldNsis, OldV2: Boolean;
  { The Run value A2DPWB points at a 2.0.x core (or this one): it becomes
    BlueCaster. OldRun: its command line as read; StartupApproved: Task
    Manager's enabled/disabled state of it (StartupApprovedKey), carried
    over too }
  TakeOverOldRun, HasStartupApproved: Boolean;
  OldRun: String;
  StartupApproved: AnsiString;
  { The language chosen before (an app language code, AppLanguage), read
    before 2.0.x's uninstaller deletes it; whether this Setup was given one
    (AskLanguage, /LANG=) }
  PrevLanguage: String;
  LanguageChosen: Boolean;
  { The Ready page's list below its note (ReadyNote) }
  ReadyMemoGap, ReadyMemoBottom: Integer;

function HasParam(const Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then begin
      Result := True;
      Exit;
    end;
end;

function HasParamPrefix(const Prefix: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(Copy(ParamStr(I), 1, Length(Prefix)), Prefix) = 0 then begin
      Result := True;
      Exit;
    end;
end;

{ Where AskLanguage puts the copy of Setup it starts }
function RelaunchDir: String;
begin
  Result := AddBackslash(GetTempDir) + 'BlueCaster-setup';
end;

{ The Select Language dialog of a new installation, preselected with the
  language Setup chose from the Windows display language. Another choice
  starts Setup again with /LANG= (the language cannot change once Setup
  runs): False then, and this Setup ends. Setup's loader keeps its .exe
  locked until this Setup has ended (CreateProcess fails with error 5), so
  a copy in RelaunchDir is started; the next Setup deletes it. }
function AskLanguage: Boolean;
var
  Names, Codes, Captions: TArrayOfString;
  Form: TSetupForm;
  Lbl: TNewStaticText;
  Combo: TNewComboBox;
  OKButton, CancelButton: TNewButton;
  Params, CopyExe: String;
  Bytes: AnsiString;
  I, W, Code: Integer;
begin
  { The [Languages] above, each in its own language }
  Names := ['en', 'ja', 'de', 'fr', 'es', 'ko', 'zhcn', 'zhtw', 'uk', 'ru', 'tr', 'ptbr'];
  { Their AppLanguage }
  Codes := ['en', 'ja', 'de', 'fr', 'es', 'ko', 'zh-CN', 'zh-TW', 'uk', 'ru', 'tr', 'pt-BR'];
  Captions := ['English', '日本語', 'Deutsch', 'Français', 'Español', '한국어', '简体中文', '繁體中文', 'Українська', 'Русский', 'Türkçe', 'Português (Brasil)'];
  Form := CreateCustomForm(320, 80, False, False);
  try
    Form.Caption := SetupMessage(msgSelectLanguageTitle);
    Lbl := TNewStaticText.Create(Form);
    Lbl.Parent := Form;
    Lbl.Left := ScaleX(10);
    Lbl.Top := ScaleY(10);
    Lbl.Caption := SetupMessage(msgSelectLanguageLabel);
    { Just wide enough for "Select the language to use during the
      installation." on one line (issue #86: 220 cut it, a fixed 320 left
      a wide gap after it); a longer translation wraps at 320, and the form
      grows with it }
    W := Lbl.Width + ScaleX(20);
    if W < ScaleX(220) then
      W := ScaleX(220);
    if W > ScaleX(320) then
      W := ScaleX(320);
    Form.ClientWidth := W;
    Lbl.Width := Form.ClientWidth - ScaleX(20);
    Lbl.WordWrap := True;
    Lbl.AdjustHeight;
    Combo := TNewComboBox.Create(Form);
    Combo.Parent := Form;
    Combo.Style := csDropDownList;
    Combo.Left := ScaleX(10);
    Combo.Top := Lbl.Top + Lbl.Height + ScaleY(8);
    Combo.Width := Form.ClientWidth - ScaleX(20);
    Form.ClientHeight := Combo.Top + Combo.Height + ScaleY(12 + 23 + 10);
    for I := 0 to GetArrayLength(Names) - 1 do begin
      Combo.Items.Add(Captions[I]);
      if Names[I] = ActiveLanguage then
        Combo.ItemIndex := I;
    end;
    { The one chosen for 2.0.x (its setup's AppId is not this one's, so
      Setup did not take it itself) }
    for I := 0 to GetArrayLength(Codes) - 1 do
      if CompareText(Codes[I], PrevLanguage) = 0 then
        Combo.ItemIndex := I;
    OKButton := TNewButton.Create(Form);
    OKButton.Parent := Form;
    OKButton.Caption := SetupMessage(msgButtonOK);
    OKButton.ModalResult := mrOk;
    OKButton.Default := True;
    CancelButton := TNewButton.Create(Form);
    CancelButton.Parent := Form;
    CancelButton.Caption := SetupMessage(msgButtonCancel);
    CancelButton.ModalResult := mrCancel;
    CancelButton.Cancel := True;
    W := Form.CalculateButtonWidth([OKButton.Caption, CancelButton.Caption]);
    OKButton.Width := W;
    CancelButton.Width := W;
    OKButton.Height := ScaleY(23);
    CancelButton.Height := ScaleY(23);
    CancelButton.Left := Form.ClientWidth - ScaleX(10) - W;
    OKButton.Left := CancelButton.Left - ScaleX(6) - W;
    OKButton.Top := Form.ClientHeight - ScaleY(23 + 10);
    CancelButton.Top := OKButton.Top;
    Form.ActiveControl := Combo;
    if Form.ShowModal <> mrOk then begin
      Result := False;
      Exit;
    end;
    Result := (Combo.ItemIndex < 0) or (Names[Combo.ItemIndex] = ActiveLanguage);
    if Result then begin
      LanguageChosen := True;
      Exit;
    end;
    { Setup's own arguments again, but /SL5= (the loader's) }
    Params := '/LANG=' + Names[Combo.ItemIndex];
    for I := 1 to ParamCount do
      if CompareText(Copy(ParamStr(I), 1, 5), '/SL5=') <> 0 then
        Params := Params + ' ' + AddQuotes(ParamStr(I));
    Log('Language ' + Names[Combo.ItemIndex] + ' chosen: starting Setup again with ' + Params);
    { FileCopy fails on it too; its bytes can be read }
    CopyExe := RelaunchDir + '\' + ExtractFileName(ExpandConstant('{srcexe}'));
    if not ForceDirectories(RelaunchDir) or not LoadStringFromFile(ExpandConstant('{srcexe}'), Bytes) or
       not SaveStringToFile(CopyExe, Bytes, False) then begin
      Log('Setup could not be copied to ' + CopyExe + ': staying in ' + ActiveLanguage);
      Result := True;
    end else if not Exec(CopyExe, Params, '', SW_SHOWNORMAL, ewNoWait, Code) then begin
      Log(Format('Setup did not start again (%s): staying in %s', [SysErrorMessage(Code), ActiveLanguage]));
      Result := True;
    end;
  finally
    Form.Free;
  end;
end;

function IsUpdate: Boolean;
begin
  Result := UpdateMode;
end;

function WantDesktopIcon: Boolean;
begin
  Result := WizardIsTaskSelected('desktopicon') or HadDesktopIcon;
end;

{ A new installation's folder. Not the folder of 2.0.x (NSIS or this setup
  before 3.0.0): that one is uninstalled, under its old name. An update of
  this installation keeps its own (UsePreviousAppDir). }
function DefaultDir(Param: String): String;
begin
  Result := ExpandConstant('{localappdata}\{#AppName}');
end;

{ [Registry]: the language chosen in this Setup, else the one chosen before
  (a silent update from 2.0.x runs in the Windows display language) }
function SetupLanguage(Param: String): String;
begin
  if LanguageChosen or (PrevLanguage = '') then
    Result := CustomMessage('AppLanguage')
  else
    Result := PrevLanguage;
end;

{ The settings folder, as the core finds it }
function ConfigDir: String;
begin
  Result := GetEnv('BLUECASTER_CONFIG_DIR');
  if Result = '' then
    Result := ExpandConstant('{userappdata}\BlueCaster');
end;

{ '"C:\...\unins000.exe" /x' -> 'C:\...\unins000.exe' }
function UnquotedPath(S: String): String;
var
  P: Integer;
begin
  S := Trim(S);
  if (Length(S) > 0) and (S[1] = '"') then begin
    Delete(S, 1, 1);
    P := Pos('"', S);
    if P > 0 then
      S := Copy(S, 1, P - 1);
  end;
  Result := S;
end;

{ Waits up to Seconds for the key to go (uninstallers that finish in a copy
  of themselves). True when it went. }
function WaitForKeyGone(const RootKey: Integer; const SubKey: String; const Seconds: Integer): Boolean;
var
  I: Integer;
begin
  for I := 1 to Seconds * 2 do begin
    if not RegKeyExists(RootKey, SubKey) then
      Break;
    Sleep(500);
  end;
  Result := not RegKeyExists(RootKey, SubKey);
end;

{ Asks the running v2 core of this user to exit (the copy in Dir speaks to
  whichever core holds the user's pipe): the stream stops and the adapter is
  released. True when one ran. }
function CloseCoreExe(const Exe: String): Boolean;
var
  Code: Integer;
begin
  Result := False;
  if not FileExists(Exe) then
    Exit;
  { Exit code 0: it ran and has exited; 2: none ran; 1: it still runs }
  if Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) then begin
    Log(Format('%s --quit: exit code %d', [Exe, Code]));
    Result := (Code = 0) or (Code = 1);
  end;
end;

function CloseCore(const Dir: String): Boolean;
begin
  Result := CloseCoreExe(Dir + '\{#CoreExe}');
end;

{ The core of 2.0.x in Dir (a2dpwb-core.exe): it speaks to 2.0.x's pipe }
function CloseOldCore(const Dir: String): Boolean;
begin
  Result := (Dir <> '') and CloseCoreExe(AddBackslash(Dir) + OldCoreExe);
end;

{ The window ends on the core's Bye; 10 s at most }
procedure WaitForAppExit;
var
  I: Integer;
begin
  for I := 1 to 50 do begin
    if not CheckForMutexes(AppMutexes) then
      Exit;
    Sleep(200);
  end;
  Log('BlueCaster still runs');
end;

{ The service add-on is registered: its key in the services' list, which
  users may read (read-only, no elevation) }
function ServiceInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM, ServicesKey + ServiceName);
end;

{ With the service add-on, the window talks to the service, not to this
  folder's core: --quit does not end it. Ends the windows of this
  installation that still run (the path compared, so a portable copy or the
  service's own processes are never touched). }
procedure EndAppWindows;
var
  Locator, Wmi, Procs, Proc: Variant;
  I, Ended: Integer;
  Path: String;
begin
  Ended := 0;
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Wmi := Locator.ConnectServer('.', 'root\CIMV2');
    Procs := Wmi.ExecQuery('SELECT ProcessId, ExecutablePath FROM Win32_Process WHERE Name = ''{#AppExe}''');
    for I := 0 to Procs.Count - 1 do begin
      Proc := Procs.ItemIndex(I);
      if not VarIsNull(Proc.ExecutablePath) then begin
        Path := Proc.ExecutablePath;
        if CompareText(Path, ExpandConstant('{app}\{#AppExe}')) = 0 then begin
          Proc.Terminate(0);
          Ended := Ended + 1;
        end;
      end;
    end;
  except
    Log('Ending the window failed: ' + GetExceptionMessage);
  end;
  Log(Format('Windows of this installation ended: %d', [Ended]));
end;

{ '' when v1's mutex is free (any more). Otherwise the message the
  installation stops with; in silent mode (nobody to ask) V1Running is set
  instead. A v2 core holds that mutex too (so that v1 cannot start beside
  it): one Setup could not close (an BLUECASTER_INSTANCE test copy, elevated)
  keeps it held, hence the message names both. }
function WaitForV1Exit(var V1Running: Boolean): String;
begin
  Result := '';
  V1Running := False;
  while CheckForMutexes(V1Mutex) do begin
    if WizardSilent then begin
      V1Running := True;
      Exit;
    end;
    if MsgBox(CustomMessage('OtherRunning'), mbError, MB_RETRYCANCEL) = IDCANCEL then begin
      Result := CustomMessage('OtherRunning');
      Exit;
    end;
  end;
end;

{ Uninstalls v1 registered under RootKey (HKCU: installed for the user, HKLM:
  for all users, whose uninstaller asks for administrator rights) }
procedure UninstallV1(const RootKey: Integer);
var
  Uninstaller: String;
  Code: Integer;
begin
  if not RegQueryStringValue(RootKey, V1UninstKey, 'UninstallString', Uninstaller) then
    Exit;
  Uninstaller := UnquotedPath(Uninstaller);
  Log('Uninstalling A2DP Windows Bridge v1: ' + Uninstaller);
  if FileExists(Uninstaller) then
    ShellExec('', Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_SHOW, ewWaitUntilTerminated, Code);
  { Inno Setup's uninstaller finishes in a copy of itself }
  if not WaitForKeyGone(RootKey, V1UninstKey, 30) then begin
    Log(CustomMessage('V1Left'));
    SuppressibleMsgBox(CustomMessage('V1Left'), mbInformation, MB_OK, IDOK);
  end;
end;

{ Uninstalls an installation of Tauri's NSIS installer before this one
  installs, in this folder or another. Its uninstaller in update mode
  (/UPDATE) removes its files and its registration and keeps the shortcuts,
  the Run value, the settings and the adapters' WinUSB driver (installer.nsi
  and hooks.nsh of 2.0.x). An installation that fails or is cancelled after
  this leaves nothing installed: the setup is run again. }
procedure UninstallNsis;
var
  Uninstaller: String;
  Code: Integer;
begin
  if not RegQueryStringValue(HKCU, NsisUninstKey, 'UninstallString', Uninstaller) then
    Exit;
  Uninstaller := UnquotedPath(Uninstaller);
  if FileExists(Uninstaller) then begin
    Log('Uninstalling the NSIS installation: ' + Uninstaller);
    Exec(Uninstaller, '/S /UPDATE', '', SW_HIDE, ewWaitUntilTerminated, Code);
    { NSIS's uninstaller finishes in a copy of itself; it deletes its key
      after the files }
    if not WaitForKeyGone(HKCU, NsisUninstKey, 30) then begin
      Log('The NSIS uninstaller did not finish');
      DeleteFile(Uninstaller);
    end;
  end;
  { Nothing left to uninstall }
  RegDeleteKeyIncludingSubkeys(HKCU, NsisUninstKey);
  RegDeleteKeyIncludingSubkeys(HKCU, NsisProductKey);
  RegDeleteKeyIfEmpty(HKCU, NsisManuKey);
end;

{ The folder of 2.0.x of this setup (OldV2Guid); '' without one }
function OldV2Dir: String;
begin
  if not RegQueryStringValue(HKCU, OldV2UninstKey, 'Inno Setup: App Path', Result) then
    Result := '';
  Result := RemoveBackslashUnlessRoot(Result);
end;

{ Uninstalls A2DP Windows Bridge 2.0.x of this setup before this one
  installs: its core has exited already (PrepareToInstall). Its uninstaller
  in silent mode asks nothing and does nothing besides the uninstall: the
  adapters stay on WinUSB and the user data stays (its
  InitializeUninstallProgressForm turns both off when UninstallSilent), for
  the app to take over. It deletes its shortcuts, its SetupLanguage value
  and its Run value when that points at its core (read before, in
  PrepareToInstall). }
procedure UninstallOldV2;
var
  Uninstaller: String;
  Code: Integer;
begin
  if not RegQueryStringValue(HKCU, OldV2UninstKey, 'UninstallString', Uninstaller) then
    Exit;
  Uninstaller := UnquotedPath(Uninstaller);
  if not FileExists(Uninstaller) then begin
    { Its folder has gone: nothing left to uninstall }
    Log('A2DP Windows Bridge 2.0.x has no uninstaller any more (' + Uninstaller + '): its registration goes');
    RegDeleteKeyIncludingSubkeys(HKCU, OldV2UninstKey);
    Exit;
  end;
  Log('Uninstalling A2DP Windows Bridge 2.0.x: ' + Uninstaller);
  { Nothing that deletes the user data: no page, no choice in silent mode }
  if not Exec(Uninstaller, '/SILENT /NORESTART /SUPPRESSMSGBOXES', '', SW_SHOW, ewWaitUntilTerminated, Code) then
    Log(Format('Its uninstaller did not start: %s', [SysErrorMessage(Code)]));
  { Inno Setup's uninstaller finishes in a copy of itself }
  if WaitForKeyGone(HKCU, OldV2UninstKey, 30) then
    Exit;
  if FileExists(Uninstaller) then begin
    { Kept: Settings > Apps can still remove it }
    Log(CustomMessage('V2Left'));
    SuppressibleMsgBox(FmtMessage(CustomMessage('V2Left'), [CustomMessage('DeleteChoice')]), mbInformation, MB_OK, IDOK);
  end else begin
    Log('The uninstaller of 2.0.x has gone, its registration not: it goes');
    RegDeleteKeyIncludingSubkeys(HKCU, OldV2UninstKey);
  end;
end;

{ Cmd (a Run value) starts one of Exes in Dir }
function RunPointsInto(const Cmd, Dir: String; const Exes: TArrayOfString): Boolean;
var
  I: Integer;
begin
  Result := False;
  if Dir = '' then
    Exit;
  for I := 0 to GetArrayLength(Exes) - 1 do
    if Pos(Lowercase(AddBackslash(Dir) + Exes[I]), Lowercase(Cmd)) > 0 then begin
      Result := True;
      Exit;
    end;
end;

{ The Run value A2DPWB starts a 2.0.x core of an installation that is
  replaced (2.0.x of this setup, the NSIS one) or a core in this folder }
function OldRunIsOurs(const Cmd: String): Boolean;
var
  Exes: TArrayOfString;
  NsisDir: String;
begin
  Exes := [OldCoreExe, 'a2dpwb.exe', '{#CoreExe}', '{#AppExe}'];
  if not RegQueryStringValue(HKCU, NsisProductKey, '', NsisDir) then
    NsisDir := '';
  Result := RunPointsInto(Cmd, OldV2Dir, Exes) or RunPointsInto(Cmd, RemoveBackslashUnlessRoot(NsisDir), Exes) or
    RunPointsInto(Cmd, ExpandConstant('{app}'), Exes);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := PassiveMode;
end;

{ An update's pages say "update" where Setup's own messages say "install" }
procedure UpdateWording(CurPageID: Integer);
begin
  case CurPageID of
    wpReady:
      begin
        WizardForm.PageNameLabel.Caption := CustomMessage('UpdateReady');
        WizardForm.PageDescriptionLabel.Caption := FmtMessage(CustomMessage('UpdateReadyLabel1'), ['{#AppName}']);
        WizardForm.ReadyLabel.Caption := CustomMessage('UpdateReadyLabel2');
        WizardForm.NextButton.Caption := CustomMessage('UpdateButton');
      end;
    wpPreparing:
      begin
        WizardForm.PageNameLabel.Caption := CustomMessage('UpdatePreparing');
        WizardForm.PageDescriptionLabel.Caption := FmtMessage(CustomMessage('UpdatePreparingDesc'), ['{#AppName}']);
      end;
    wpInstalling:
      begin
        WizardForm.PageNameLabel.Caption := CustomMessage('UpdateInstalling');
        WizardForm.PageDescriptionLabel.Caption := FmtMessage(CustomMessage('UpdateInstallingLabel'), ['{#AppName}']);
      end;
    wpFinished:
      { Not when it asks for a restart: Setup's text then }
      if not WizardForm.YesRadio.Visible then begin
        WizardForm.FinishedHeadingLabel.Caption := FmtMessage(CustomMessage('UpdateFinishedHeading'), ['{#AppName}']);
        WizardForm.FinishedLabel.Caption :=
          FmtMessage(CustomMessage('UpdateFinishedLabel'), ['{#AppName}', '{#AppVersion}']) + #13#10#13#10 +
          SetupMessage(msgClickFinish);
      end;
  end;
end;

procedure InitializeWizard;
var
  NoIcons, Deselected: String;
begin
  { The Start Menu task alone decides about the folder (there is no Select
    Start Menu Folder page any more): an earlier installation's "Don't create
    a Start Menu folder" turns the task off instead }
  if RegQueryStringValue(HKCU, UninstKey, 'Inno Setup: No Icons', NoIcons) and (NoIcons = '1') then
    WizardSelectTasks('!startmenuicon');
  { 2.0.x of this setup: its choices, as UsePreviousTasks does for this
    AppId (the desktop shortcut: WantDesktopIcon) }
  if OldV2 and not RegKeyExists(HKCU, UninstKey) then begin
    if (RegQueryStringValue(HKCU, OldV2UninstKey, 'Inno Setup: No Icons', NoIcons) and (NoIcons = '1')) or
       (RegQueryStringValue(HKCU, OldV2UninstKey, 'Inno Setup: Deselected Tasks', Deselected) and
        (Pos(',startmenuicon,', ',' + Lowercase(Deselected) + ',') > 0)) then
      WizardSelectTasks('!startmenuicon');
    if RegQueryStringValue(HKCU, OldV2UninstKey, 'Inno Setup: Deselected Tasks', Deselected) and
       (Pos(',desktopicon,', ',' + Lowercase(Deselected) + ',') > 0) then
      WizardSelectTasks('!desktopicon');
  end;
  WizardForm.NoIconsCheck.Checked := False;
  if not IsUpgrade then
    Exit;
  { As SetupWindowTitle, with AppVerName }
  WizardForm.Caption := FmtMessage(CustomMessage('UpdateTitle'), ['{#AppName} {#AppVersion}']);
  { The NSIS installer always made a desktop shortcut: one the user deleted
    stays deleted (this installation's update keeps the previous choice
    itself, UsePreviousTasks) }
  if RegKeyExists(HKCU, NsisUninstKey) and not RegKeyExists(HKCU, UninstKey) and
     not FileExists(ExpandConstant('{autodesktop}\A2DP Windows Bridge.lnk')) then
    WizardSelectTasks('!desktopicon');
end;

{ The Ready page says that the earlier versions found go first, under its
  label, in plain wrapped text (issue #86: say plainly that they go; the
  list below cut off the end of a longer text). The list keeps its bottom.
  Runs on every visit of the page: UpdateWording sets the label anew. }
procedure ReadyNote;
var
  Found, Sep: String;
begin
  if not (OldV1 or OldNsis or OldV2) then
    Exit;
  if ReadyMemoBottom = 0 then begin
    ReadyMemoGap := WizardForm.ReadyMemo.Top - (WizardForm.ReadyLabel.Top + WizardForm.ReadyLabel.Height);
    ReadyMemoBottom := WizardForm.ReadyMemo.Top + WizardForm.ReadyMemo.Height;
  end;
  Sep := CustomMessage('OldSep');
  StringChangeEx(Sep, '%_', ' ', True);
  Found := '';
  if OldV1 then
    Found := CustomMessage('OldV1');
  if OldNsis then begin
    if Found <> '' then
      Found := Found + Sep;
    Found := Found + CustomMessage('OldNsis');
  end;
  if OldV2 then begin
    if Found <> '' then
      Found := Found + Sep;
    Found := Found + CustomMessage('OldV2');
  end;
  WizardForm.ReadyLabel.Caption := WizardForm.ReadyLabel.Caption + #13#10#13#10 +
    FmtMessage(CustomMessage('OldVersionsText'), [Found]);
  WizardForm.ReadyLabel.AdjustHeight;
  WizardForm.ReadyMemo.Top := WizardForm.ReadyLabel.Top + WizardForm.ReadyLabel.Height + ReadyMemoGap;
  WizardForm.ReadyMemo.Height := ReadyMemoBottom - WizardForm.ReadyMemo.Top;
end;

{ ...except the pages Setup shows anyway: Ready, the list of programs to
  close (closed, the default) and Finished. Next is clicked once the page
  is up (BM_CLICK posted: a click during the page change is lost). }
procedure CurPageChanged(CurPageID: Integer);
begin
  if IsUpgrade then
    UpdateWording(CurPageID);
  if CurPageID = wpReady then
    ReadyNote;
  if PassiveMode and ((CurPageID = wpReady) or (CurPageID = wpPreparing) or (CurPageID = wpFinished)) then
    PostMessage(WizardForm.NextButton.Handle, $00F5, 0, 0);
end;

function InitializeSetup: Boolean;
begin
  UpdateMode := HasParam('/UPDATE');
  KeepV1 := HasParam('/KEEPV1');
  Result := True;
  { An earlier AskLanguage's copy (this Setup's own, if it is one, is
    locked and stays) }
  DelTree(RelaunchDir, True, True, True);
  { The updater of 2.0.2-beta.5 and earlier runs the new installer as an
    NSIS one: "/P /UPDATE /R /ARGS". Silent mode cannot be turned on here,
    and Setup's loader keeps its .exe locked, so it cannot start itself
    again with /SILENT either: every page is skipped instead (ShouldSkipPage),
    which leaves the progress, as NSIS's passive mode did. }
  PassiveMode := HasParam('/P') and not WizardSilent;
  if PassiveMode then
    Log('NSIS passive mode (/P): the pages are skipped');
  OldV2 := RegKeyExists(HKCU, OldV2UninstKey);
  IsUpgrade := RegKeyExists(HKCU, UninstKey) or RegKeyExists(HKCU, NsisUninstKey) or OldV2 or
    (not KeepV1 and (RegKeyExists(HKCU, V1UninstKey) or RegKeyExists(HKLM, V1UninstKey)));
  if IsUpgrade then
    Log('Updating an earlier installation');
  OldNsis := RegKeyExists(HKCU, NsisUninstKey);
  { Before 2.0.x's uninstaller deletes it }
  if not RegQueryStringValue(HKCU, LanguageKey, 'SetupLanguage', PrevLanguage) or (Trim(PrevLanguage) = '') then
    if not RegQueryStringValue(HKCU, OldLanguageKey, 'SetupLanguage', PrevLanguage) then
      PrevLanguage := '';
  PrevLanguage := Trim(PrevLanguage);
  LanguageChosen := HasParamPrefix('/LANG=');
  OldV1 := not KeepV1 and (RegKeyExists(HKCU, V1UninstKey) or RegKeyExists(HKLM, V1UninstKey));
  { Asked once: an update of this installation has its language. Nobody to
    ask in silent and passive mode. }
  if not RegKeyExists(HKCU, UninstKey) and not WizardSilent and not PassiveMode and
     not HasParamPrefix('/LANG=') then
    Result := AskLanguage;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  NsisDir, OldRun: String;
  V1Running: Boolean;
begin
  Result := '';
  { The service add-on keeps its own copy and its processes (not this
    folder's): Restart Manager ends only the window here }
  if ServiceInstalled then
    Log('The service add-on is installed: it keeps its own copy');
  CoreWasRunning := CloseCore(ExpandConstant('{app}'));
  HadDesktopIcon := FileExists(ExpandConstant('{autodesktop}\{#AppName}.lnk')) or
    FileExists(ExpandConstant('{autodesktop}\A2DP Windows Bridge.lnk'));
  if RegKeyExists(HKCU, NsisUninstKey) then begin
    if RegQueryStringValue(HKCU, NsisProductKey, '', NsisDir) and (NsisDir <> '') and
       CloseOldCore(NsisDir) then
      CoreWasRunning := True;
  end;
  { 2.0.x of this setup: its core (a2dpwb-core.exe, 2.0.x's pipe) }
  if OldV2 and CloseOldCore(OldV2Dir) then
    CoreWasRunning := True;
  { A core still runs with no installed copy to ask (a new installation
    beside a portable or development build): this Setup's own copy asks it.
    It holds v1's mutex as well, which read as "v1 is running" below. A
    2.0.x core that runs from elsewhere is not asked (another pipe): it
    reads as "v1 is running" (OtherRunning). }
  if CheckForMutexes(CoreMutex) then begin
    try
      ExtractTemporaryFile('{#CoreExe}');
      if CloseCore(ExpandConstant('{tmp}')) then
        CoreWasRunning := True;
    except
      Log('Extracting the core to close the running one failed: ' + GetExceptionMessage);
    end;
  end;
  if CheckForMutexes(OldCoreMutex) then
    Log('A core of A2DP Windows Bridge 2.0.x still runs');

  { "Start with Windows": BlueCaster's value, or 2.0.x's (A2DPWB) when it
    starts a core of an installation replaced here, read before 2.0.x's
    uninstaller deletes it. An A2DPWB value that starts anything else is
    left alone, but v1's (below). }
  RunWasSet := RegValueExists(HKCU, RunKey, RunValue);
  TakeOverOldRun := RegQueryStringValue(HKCU, RunKey, OldRunValue, OldRun) and OldRunIsOurs(OldRun);
  if TakeOverOldRun then begin
    Log('The Run value ' + OldRunValue + ' (' + OldRun + ') becomes ' + RunValue);
    RunWasSet := True;
    { Disabled in Task Manager's Startup tab stays disabled }
    HasStartupApproved := RegQueryBinaryValue(HKCU, StartupApprovedKey, OldRunValue, StartupApproved);
    if HasStartupApproved then
      Log('Its Task Manager startup state is carried over');
  end;
  if not KeepV1 then begin
    { v1's (A2DPWB.exe, value A2DPWB), read before v1's uninstaller deletes it }
    if not TakeOverOldRun and RegQueryStringValue(HKCU, RunKey, OldRunValue, OldRun) and
       (Pos('\a2dpwb.exe', Lowercase(OldRun)) > 0) then
      RunWasSet := True;
    Result := WaitForV1Exit(V1Running);
    if Result <> '' then
      Exit;
    if V1Running then
      Log('A2DP Windows Bridge v1 is running: it stays installed')
    else begin
      UninstallV1(HKCU);
      UninstallV1(HKLM);
    end;
  end;

  { Last, once nothing above can stop the installation }
  if RegKeyExists(HKCU, NsisUninstKey) then begin
    WaitForAppExit;
    UninstallNsis;
  end;
  if RegKeyExists(HKCU, OldV2UninstKey) then begin
    WaitForAppExit;
    UninstallOldV2;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
  Cur: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  if RunWasSet then
    RegWriteStringValue(HKCU, RunKey, RunValue, '"' + ExpandConstant('{app}\{#CoreExe}') + '" --background');
  { 2.0.x's value, unless its uninstaller deleted it already or it was
    changed meanwhile (it is compared, not judged again: the keys
    OldRunIsOurs reads are gone by now for the NSIS one) }
  if TakeOverOldRun and RegQueryStringValue(HKCU, RunKey, OldRunValue, Cur) and (Cur = OldRun) then
    RegDeleteValue(HKCU, RunKey, OldRunValue);
  if HasStartupApproved then begin
    if not RegValueExists(HKCU, StartupApprovedKey, RunValue) then
      RegWriteBinaryValue(HKCU, StartupApprovedKey, RunValue, StartupApproved);
    { The old state is of no use once its Run value is gone }
    RegDeleteValue(HKCU, StartupApprovedKey, OldRunValue);
  end;
  { 2.0.x's language (now in LanguageKey), unless its uninstaller deleted it }
  RegDeleteValue(HKCU, OldLanguageKey, 'SetupLanguage');
  RegDeleteKeyIfEmpty(HKCU, OldLanguageKey);
  { An update starts the window, which starts the core }
  if UpdateMode then
    Exec(ExpandConstant('{app}\{#AppExe}'), '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code)
  else if CoreWasRunning then
    Exec(ExpandConstant('{app}\{#CoreExe}'), '--background', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code);
end;

function HasRecords(const Dir: String): Boolean;
var
  Find: TFindRec;
begin
  Result := FindFirst(Dir + '\*.json', Find);
  if Result then
    FindClose(Find);
end;

{ The adapters BlueCaster put on WinUSB, as the core records them: one record per
  adapter in <settings>\adapters\driver\ (the result of `bluecaster-driver
  assign`, app/src/core/src/driver.rs), deleted on "Restore driver". Before
  3.0.0 they were in <settings>\driver\, and in %APPDATA%\A2DPWB\driver\
  until the app has taken that folder over: the first folder with records.
  Restoring needs the driver tool next to the uninstaller. }
function DriverRecords: String;
var
  Dirs: TArrayOfString;
  I: Integer;
begin
  Dirs := [ConfigDir + '\adapters\driver', ConfigDir + '\driver', ExpandConstant('{userappdata}\A2DPWB\driver')];
  for I := 0 to GetArrayLength(Dirs) - 1 do
    if HasRecords(Dirs[I]) then begin
      Result := Dirs[I];
      Exit;
    end;
  Result := Dirs[0];
end;

function CanRestoreDrivers: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\{#DriverExe}')) and HasRecords(DriverRecords);
end;

{ Bluetooth adapters on WinUSB that no record gives back (put there by
  Zadig, v1 or by hand): `bluecaster-driver unrecorded` lists them without a
  UAC prompt, exit code 0 when there is one (issue #86) }
function HasUnrecordedAdapters: Boolean;
var
  Code: Integer;
begin
  Result := FileExists(ExpandConstant('{app}\{#DriverExe}')) and
    Exec(ExpandConstant('{app}\{#DriverExe}'), 'unrecorded --records "' + DriverRecords + '"', '', SW_HIDE, ewWaitUntilTerminated, Code) and
    (Code = 0);
  Log(Format('Bluetooth adapters on WinUSB without a record: %d', [Ord(Result)]));
end;

{ VB-CABLE's setup, as VB-CABLE registered it; '' when it is not installed }
function VbCableRemover: String;
begin
  if not RegQueryStringValue(HKLM64, VbCableUninstKey, 'UninstallString', Result) then
    Result := '';
  Result := UnquotedPath(Result);
  if (Result <> '') and not FileExists(Result) then
    Result := '';
end;

{ A root media device whose service's driver is the Hi-Fi Cable's (no
  administrator needed to read them) }
function HiFiDeviceInstalled: Boolean;
var
  Root: Integer;
  Devices: TArrayOfString;
  Service, Image: String;
  I: Integer;
begin
  Result := False;
  if IsWin64 then
    Root := HKLM64
  else
    Root := HKLM;
  if not RegGetSubkeyNames(Root, RootMediaKey, Devices) then
    Exit;
  for I := 0 to GetArrayLength(Devices) - 1 do
    if RegQueryStringValue(Root, RootMediaKey + '\' + Devices[I], 'Service', Service) and (Service <> '') and
       RegQueryStringValue(Root, ServicesKey + Service, 'ImagePath', Image) and
       (Pos(HiFiDriverName, Lowercase(Image)) > 0) then begin
      Result := True;
      Exit;
    end;
end;

{ The Hi-Fi Cable's setup: that of the package it came in (ASIO Bridge's
  registration), else its own registration's, else the copy in
  VB\CABLEHiFi; '' when its device is not installed or no setup is found }
function HiFiRemover: String;
var
  Path: String;
begin
  Result := '';
  if not HiFiDeviceInstalled then
    Exit;
  if RegQueryStringValue(HKLM32, AsioBridgeUninstKey, 'UninstallString', Path) and FileExists(UnquotedPath(Path)) then
    Result := UnquotedPath(Path)
  else if RegQueryStringValue(HKLM64, HiFiUninstKey, 'UninstallString', Path) and FileExists(UnquotedPath(Path)) then
    Result := UnquotedPath(Path)
  else if FileExists(ExpandConstant('{commonpf64}\VB\CABLEHiFi\VBCABLE_Setup_x64.exe')) then
    Result := ExpandConstant('{commonpf64}\VB\CABLEHiFi\VBCABLE_Setup_x64.exe');
end;

{ Adds a choice of the uninstall page below Top, from Left and Width wide:
  a bold check box and the text under it; returns the box, and Top below
  the text }
function AddChoice(Page: TNewNotebookPage; const Caption, Text: String; Checked: Boolean;
  Left, Width: Integer; var Top: Integer): TNewCheckBox;
var
  Hint: TNewStaticText;
begin
  Result := TNewCheckBox.Create(Page);
  Result.Parent := Page;
  Result.Caption := Caption;
  Result.Font.Style := [fsBold];
  Result.Checked := Checked;
  Result.Left := Left;
  Result.Top := Top;
  Result.Width := Width;
  Result.Height := ScaleY(20);
  Hint := TNewStaticText.Create(Page);
  Hint.Parent := Page;
  Hint.AutoSize := False;
  Hint.WordWrap := True;
  Hint.Caption := Text;
  Hint.Left := Left + ScaleX(20);
  Hint.Top := Top + ScaleY(22);
  Hint.Width := Width - ScaleX(20);
  Hint.AdjustHeight;
  Top := Hint.Top + Hint.Height + ScaleY(14);
end;

{ The uninstall's choices on a page of the uninstall wizard itself (issue
  86: a dialog box of its own looked out of place), before anything is
  removed: give the adapters back to Windows and delete the user data. The
  first is on when BlueCaster put an adapter on WinUSB (it has the record),
  off when only adapters without a record are on WinUSB (Windows then
  chooses their driver; one may be on WinUSB for something else), and not
  shown with neither. The user data is on by default. VB-CABLE and the
  Hi-Fi Cable are offered when installed, off by default: other apps may
  use them (issue #86). No word of v1: Setup
  uninstalled it, and the running v2 core holds v1's mutex too (issue #86:
  "v1 is still on this PC" with no v1). The choices line up with the page
  description, as on Setup's pages. Uninstall goes on, Cancel stops the
  uninstall.
  Silent mode shows no page and chooses neither: nobody to ask, and a silent
  uninstall must not raise a UAC prompt. }
procedure InitializeUninstallProgressForm();
var
  Page, ProgressPage: TNewNotebookPage;
  RestoreBox, DeleteBox, VbCableBox, HiFiBox, ServiceBox: TNewCheckBox;
  UninstallButton: TNewButton;
  VbCable, HiFi, DataDirs, Sep: String;
  PageName, PageDescription: String;
  Left, Width, Top: Integer;
  HasService: Boolean;
begin
  RestoreChosen := False;
  RestoreUnrecorded := False;
  DeleteData := False;
  VbCableSetup := '';
  HiFiSetup := '';
  HasService := ServiceInstalled;
  ServiceFound := HasService;
  { Silent: nobody to ask, and the service must not stay behind
    (RemoveService decides whether it can go without a prompt) }
  RemoveServiceChosen := HasService;
  if UninstallSilent then
    Exit;
  ProgressPage := UninstallProgressForm.InnerNotebook.ActivePage;
  Page := TNewNotebookPage.Create(UninstallProgressForm);
  Page.Notebook := UninstallProgressForm.InnerNotebook;
  Page.Parent := UninstallProgressForm.InnerNotebook;
  Page.Align := alClient;
  { Setup's pages: the content starts under the description and keeps the
    same margin on the right (the notebook here is wider) }
  Left := UninstallProgressForm.PageDescriptionLabel.Left - UninstallProgressForm.InnerNotebook.Left;
  if Left < 0 then
    Left := 0;
  Width := UninstallProgressForm.ClientWidth - 2 * UninstallProgressForm.PageDescriptionLabel.Left;
  if Width > Page.ClientWidth - Left then
    Width := Page.ClientWidth - Left;
  Top := 0;
  { First: it goes first (it holds the adapter and the cables' capture) }
  ServiceBox := nil;
  if HasService then
    ServiceBox := AddChoice(Page, CustomMessage('ServiceChoice'), CustomMessage('ServiceChoiceText'), True, Left, Width, Top);
  RestoreBox := nil;
  if CanRestoreDrivers then
    RestoreBox := AddChoice(Page, CustomMessage('RestoreChoice'), CustomMessage('RestoreChoiceText'), True, Left, Width, Top)
  else if HasUnrecordedAdapters then begin
    RestoreUnrecorded := True;
    RestoreBox := AddChoice(Page, CustomMessage('RestoreChoice'), CustomMessage('RestoreChoiceUnrecordedText'), False, Left, Width, Top);
  end;
  { Only the settings folder itself, not one BLUECASTER_CONFIG_DIR names;
    with the service, also the service's data folder, which the set-up
    tool deletes (--remove-data) }
  DataDirs := ExpandConstant('{userappdata}\BlueCaster');
  if HasService then begin
    Sep := CustomMessage('OldSep');
    StringChangeEx(Sep, '%_', ' ', True);
    DataDirs := DataDirs + Sep + ExpandConstant('{commonappdata}\BlueCaster');
  end;
  DeleteBox := AddChoice(Page, CustomMessage('DeleteChoice'),
    FmtMessage(CustomMessage('DeleteChoiceText'), [DataDirs]), True, Left, Width, Top);
  VbCable := VbCableRemover;
  HiFi := HiFiRemover;
  VbCableBox := nil;
  HiFiBox := nil;
  if VbCable <> '' then
    VbCableBox := AddChoice(Page, FmtMessage(CustomMessage('RemoveCableChoice'), ['VB-CABLE']),
      CustomMessage('RemoveCableChoiceText'), False, Left, Width, Top);
  if HiFi <> '' then
    HiFiBox := AddChoice(Page, FmtMessage(CustomMessage('RemoveCableChoice'), ['Hi-Fi Cable']),
      CustomMessage('RemoveCableChoiceText'), False, Left, Width, Top);

  UninstallProgressForm.InnerNotebook.ActivePage := Page;
  PageName := UninstallProgressForm.PageNameLabel.Caption;
  PageDescription := UninstallProgressForm.PageDescriptionLabel.Caption;
  UninstallProgressForm.PageNameLabel.Caption := CustomMessage('UninstallChoices');
  UninstallProgressForm.PageDescriptionLabel.Caption := FmtMessage(CustomMessage('UninstallChoicesLabel'), ['{#AppName}']);

  UninstallButton := TNewButton.Create(UninstallProgressForm);
  UninstallButton.Parent := UninstallProgressForm;
  UninstallButton.Caption := CustomMessage('UninstallButton');
  { Wide enough for its caption ("アンインストール(&U)" was cut off) }
  UninstallButton.Width := UninstallProgressForm.CalculateButtonWidth([CustomMessage('UninstallButton')]);
  if UninstallButton.Width < UninstallProgressForm.CancelButton.Width then
    UninstallButton.Width := UninstallProgressForm.CancelButton.Width;
  UninstallButton.Height := UninstallProgressForm.CancelButton.Height;
  UninstallButton.Top := UninstallProgressForm.CancelButton.Top;
  UninstallButton.Left := UninstallProgressForm.CancelButton.Left - UninstallButton.Width - ScaleX(10);
  UninstallButton.ModalResult := mrOk;
  UninstallButton.Default := True;
  UninstallProgressForm.CancelButton.Enabled := True;
  UninstallProgressForm.CancelButton.ModalResult := mrCancel;
  UninstallProgressForm.ActiveControl := UninstallButton;

  if UninstallProgressForm.ShowModal = mrCancel then
    Abort;

  RemoveServiceChosen := (ServiceBox <> nil) and ServiceBox.Checked;
  RestoreChosen := (RestoreBox <> nil) and RestoreBox.Checked;
  DeleteData := DeleteBox.Checked;
  if (VbCableBox <> nil) and VbCableBox.Checked then
    VbCableSetup := VbCable;
  if (HiFiBox <> nil) and HiFiBox.Checked then
    HiFiSetup := HiFi;
  Log(Format('Uninstall choices: restore drivers %d (without records %d), delete user data %d', [Ord(RestoreChosen), Ord(RestoreUnrecorded), Ord(DeleteData)]));
  Log(Format('Remove VB-CABLE %d (offered %d), Hi-Fi Cable %d (offered %d)', [Ord(VbCableSetup <> ''), Ord(VbCable <> ''), Ord(HiFiSetup <> ''), Ord(HiFi <> '')]));
  Log(Format('Remove the service %d (offered %d)', [Ord(RemoveServiceChosen), Ord(HasService)]));
  { Back to the progress page }
  UninstallButton.Visible := False;
  UninstallProgressForm.CancelButton.Enabled := False;
  UninstallProgressForm.CancelButton.ModalResult := mrNone;
  UninstallProgressForm.InnerNotebook.ActivePage := ProgressPage;
  UninstallProgressForm.PageNameLabel.Caption := PageName;
  UninstallProgressForm.PageDescriptionLabel.Caption := PageDescription;
end;

{ Gives the adapters BlueCaster put on WinUSB back to Windows:
  `bluecaster-driver restore --records` restores every recorded adapter with one
  UAC prompt and deletes the records of those given back. The core must be
  closed already. }
procedure RestoreDrivers;
var
  Records, Params: String;
  Code: Integer;
begin
  Records := DriverRecords;
  Params := 'restore --records "' + Records + '"';
  { Without a record: the Bluetooth adapters on WinUSB, Windows choosing
    their driver }
  if RestoreUnrecorded then
    Params := Params + ' --unrecorded';
  Log('Restoring the drivers of the adapters recorded in ' + Records + ': ' + Params);
  if not ShellExec('runas', ExpandConstant('{app}\{#DriverExe}'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code) then
    { 1223: UAC cancelled }
    Log(Format('%s did not start (%d): the adapters stay on WinUSB', ['{#DriverExe}', Code]))
  { 0: all given back (or nothing to do) }
  else if Code = 0 then
    Log('The adapters are back on their own drivers')
  else begin
    Log(Format('%s restore --records: exit code %d', ['{#DriverExe}', Code]));
    MsgBox(CustomMessage('RestoreFailed'), mbError, MB_OK);
  end;
end;

{ Removes the service add-on before anything else (it holds the adapter and
  captures the cables): `bluecaster-core.exe --service-setup remove` runs
  elevated (one UAC prompt), from this installation or, if that copy is
  gone, from the service's folder (that copy removes the service but cannot
  delete its own folder); --remove-data deletes the service's data when the
  user data goes too. True when the tool reports success (exit code 0) or
  the service is gone. A silent uninstall cannot ask: it removes the service only when
  it runs elevated already. }
function RemoveService: Boolean;
var
  Exe, Params: String;
  Code: Integer;
begin
  Result := False;
  Exe := ExpandConstant('{app}\{#CoreExe}');
  if not FileExists(Exe) then
    Exe := ExpandConstant('{commonpf64}') + '\' + ServiceFolderName + '\{#CoreExe}';
  if not FileExists(Exe) then begin
    Log('No copy of the core to remove the service with');
    Exit;
  end;
  if UninstallSilent and not IsAdmin then begin
    Log('Silent uninstall without administrator rights: the service cannot be removed without a prompt');
    Exit;
  end;
  Params := '--service-setup remove';
  if DeleteData then
    Params := Params + ' --remove-data';
  Log('Removing the service: ' + Params);
  if not ShellExec('runas', Exe, Params, '', SW_HIDE, ewWaitUntilTerminated, Code) then begin
    { 1223: UAC cancelled }
    Log(Format('The set-up tool did not start (%d)', [Code]));
    Exit;
  end;
  Log(Format('--service-setup remove: exit code %d', [Code]));
  { The service gone is what counts: the service folder's copy cannot
    delete its own folder (it stays, without a service), and a folder or
    data the tool could not delete keeps nothing running }
  Result := (Code = 0) or not ServiceInstalled;
  if Result and (Code <> 0) then
    Log('The service is gone; its folder or data may remain');
end;

{ An active output of the cable in Windows' list (Sound settings), as the
  app lists them; no administrator needed to read it }
function CableListed(const IsHiFi: Boolean): Boolean;
var
  Root: Integer;
  Outputs: TArrayOfString;
  Name, Want: String;
  State: Cardinal;
  I: Integer;
begin
  Result := False;
  if IsWin64 then
    Root := HKLM64
  else
    Root := HKLM;
  if IsHiFi then
    Want := HiFiDeviceName
  else
    Want := VbCableDeviceName;
  if not RegGetSubkeyNames(Root, RenderKey, Outputs) then
    Exit;
  for I := 0 to GetArrayLength(Outputs) - 1 do
    if RegQueryDWordValue(Root, RenderKey + '' + Outputs[I], 'DeviceState', State) and ((State and $F) = 1) and
       RegQueryStringValue(Root, RenderKey + '' + Outputs[I] + '\Properties', DeviceNameValue, Name) and
       (Pos(Want, Lowercase(Name)) > 0) then begin
      Result := True;
      Exit;
    end;
end;

{ Runs a cable's setup elevated to remove it, then checks that it has gone
  (VB-Audio documents no exit codes): IsHiFi checks the Hi-Fi Cable's
  device, else VB-CABLE's registration. UAC cancelled: it stays, no message.
  The setup runs through bluecaster-driver remove-cable, which then scans for
  hardware changes (administrator rights, so in the same elevated step):
  without the scan the output stayed in Windows' list until a restart
  (issue #86). Windows is offered a restart only if it is still listed after
  the scan, or when the scan could not run (no helper: the setup alone). }
procedure RemoveCable(const Name, Setup, Params: String; const IsHiFi: Boolean);
var
  Code, I: Integer;
  Removed, Rescanned, Listed: Boolean;
  Exe, Line, Dir: String;
begin
  Exe := ExpandConstant('{app}\{#DriverExe}');
  Rescanned := FileExists(Exe);
  if Rescanned then begin
    Line := 'remove-cable "' + Setup + '"';
    if IsHiFi then
      Line := Line + ' --hifi';
    Dir := '';
    Log(Format('Removing %s: %s remove-cable, then a scan for hardware changes', [Name, ExtractFileName(Setup)]));
  end else begin
    Exe := Setup;
    Line := Params;
    Dir := ExtractFileDir(Setup);
    Log(Format('Removing %s: %s %s', [Name, ExtractFileName(Setup), Params]));
  end;
  if not ShellExec('runas', Exe, Line, Dir, SW_HIDE, ewWaitUntilTerminated, Code) then begin
    { 1223: UAC cancelled }
    Log(Format('The setup of %s did not start (%d): it stays', [Name, Code]));
    Exit;
  end;
  Log(Format('The removal of %s: exit code %d', [Name, Code]));
  { The helper's 0: the setup ran and the scan was asked for }
  Rescanned := Rescanned and (Code = 0);
  Removed := False;
  for I := 1 to 20 do begin
    if IsHiFi then
      Removed := not HiFiDeviceInstalled
    else
      Removed := not RegKeyExists(HKLM64, VbCableUninstKey);
    if Removed then
      Break;
    Sleep(500);
  end;
  if not Removed then begin
    Log(Name + ' is still installed');
    MsgBox(FmtMessage(CustomMessage('RemoveCableFailed'), [Name]), mbError, MB_OK);
    Exit;
  end;
  Log(Name + ' removed');
  { Windows' list may follow the scan a moment later }
  Listed := True;
  for I := 1 to 20 do begin
    Listed := CableListed(IsHiFi);
    if not Listed then
      Break;
    Sleep(500);
  end;
  Log(Format('%s: scan for hardware changes %d, still listed %d', [Name, Ord(Rescanned), Ord(Listed)]));
  if Listed or not Rescanned then
    CableRestart := True;
end;

{ The cables chosen on the uninstall page, once the core (which captures
  them) has closed: one UAC prompt each }
procedure RemoveCables;
begin
  if VbCableSetup <> '' then
    RemoveCable('VB-CABLE', VbCableSetup, VbCableRemoveParams, False);
  if HiFiSetup = '' then
    Exit;
  { As the helper's remove_args }
  if Pos('hificable', Lowercase(ExtractFileName(HiFiSetup))) = 1 then
    RemoveCable('Hi-Fi Cable', HiFiSetup, HiFiPackageRemoveParams, True)
  else
    RemoveCable('Hi-Fi Cable', HiFiSetup, HiFiRemoveParams, True);
end;

{ A removed cable Windows still lists (or one removed without the scan):
  VB-Audio's setups ask for a restart then }
function UninstallNeedRestart: Boolean;
begin
  Result := CableRestart;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Cmd: String;
begin
  case CurUninstallStep of
    usUninstall:
      begin
        { Nothing is removed yet: a service that stays would keep the
          adapter and run as SYSTEM without its app, so the uninstall stops
          instead }
        if RemoveServiceChosen then begin
          if not RemoveService then begin
            SuppressibleMsgBox(CustomMessage('ServiceRemoveFailed'), mbError, MB_OK, IDOK);
            Abort;
          end;
        end else if ServiceFound then
          Log('The service stays installed');
        { The window talked to the service, not to this folder's core: it
          ends on the stopping service's Bye, or is ended here. Before
          --quit, which then also stops a core that window started when the
          service went. }
        if ServiceFound then begin
          WaitForAppExit;
          if CheckForMutexes(AppMutexes) then
            EndAppWindows;
        end;
        CloseCore(ExpandConstant('{app}'));
        WaitForAppExit;
        if RestoreChosen then
          RestoreDrivers
        else if CanRestoreDrivers or RestoreUnrecorded then
          Log('The adapters stay on WinUSB');
        RemoveCables;
      end;
    usPostUninstall:
      begin
        { With what the WebView2 window of 3.0.4 and earlier kept in
          %LOCALAPPDATA%\<identifier> (EBWebView: its cache and what its
          pages remembered). The current window keeps nothing there and
          removes that data itself when it starts (ui-host webview_data.rs);
          this covers an uninstall before that start, and files that were
          still in use then. It can go once few users update from 3.0.4. }
        if DeleteData then begin
          DelTree(ExpandConstant('{userappdata}\BlueCaster'), True, True, True);
          DelTree(ExpandConstant('{localappdata}\{#AppIdentifier}'), True, True, True);
          { What 2.0.x may have left: its settings (not taken over yet), its
            window's data }
          DelTree(ExpandConstant('{userappdata}\A2DPWB'), True, True, True);
          DelTree(ExpandConstant('{localappdata}\io.github.seiyafunaokajp.a2dpwb'), True, True, True);
        end;
        if RegQueryStringValue(HKCU, RunKey, RunValue, Cmd) and
           (Pos(Lowercase(ExpandConstant('{app}\{#CoreExe}')), Lowercase(Cmd)) > 0) then begin
          RegDeleteValue(HKCU, RunKey, RunValue);
          RegDeleteValue(HKCU, StartupApprovedKey, RunValue);
        end;
      end;
  end;
end;
