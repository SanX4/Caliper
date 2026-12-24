; *** Inno Setup version 6.5.0+ Farsi messages ***
;
; To download user-contributed translations of this file, go to:
;   https://jrsoftware.org/files/istrans/
;
; Note: When translating this text, do not add periods (.) to the end of
; messages that didn't have them already, because on those messages Inno
; Setup adds the periods automatically (appending a period would result in
; two periods being displayed).
;
; Translated by:
;   Peyman Mohammadi (peymanr34@outlook.com)
; For contributions, please visit:
; https://github.com/peymanr34/inno-setup-translations
;
; Changed for Caliper: what is seen while installing and uninstalling speaks as
; the app does.

[LangOptions]
; The following three entries are very important. Be sure to read and 
; understand the '[LangOptions] section' topic in the help file.
LanguageName=فارسی
LanguageID=$0429
LanguageCodePage=1256
RightToLeft=yes
; If the language you are translating to requires special font faces or
; sizes, uncomment any of the following entries and change them accordingly.
;DialogFontName=
;DialogFontSize=9
;DialogFontBaseScaleWidth=7
;DialogFontBaseScaleHeight=15
;WelcomeFontName=Segoe UI
;WelcomeFontSize=14

[Messages]

; *** Application titles
SetupAppTitle=نصب
SetupWindowTitle=نصب %1
UninstallAppTitle=حذف
UninstallAppFullTitle=حذف %1

; *** Misc. common
InformationTitle=اطلاعات
ConfirmTitle=تایید
ErrorTitle=خطا

; *** SetupLdr messages
SetupLdrStartupMessage=این %1 را نصب می‌کند. آیا مایل به ادامه هستید؟
LdrCannotCreateTemp=خطا در ایجاد یک فایل موقت. نصب کننده متوقف شد
LdrCannotExecTemp=خطا در اجرای فایل در پوشه موقت. نصب کننده متوقف شد
HelpTextNote=

; *** Startup error messages
LastErrorMessage=%1.%n%nخطا %2: %3
SetupFileMissing=فایل %1 در پوشه نصب وجود ندارد. لطفاً مشکل را برطرف کرده و یا یک کپی جدید از برنامه را دریافت کنید.
SetupFileCorrupt=فایل های نصب کننده آسیب دیده‌اند. لطفاً یک کپی جدید از برنامه را دریافت کنید.
SetupFileCorruptOrWrongVer=فایل های نصب کننده آسیب دیده‌اند، یا با این نسخه از نصب کننده سازگار نیستند. لطفاً مشکل را برطرف کرده و یا یک کپی جدید از برنامه را دریافت کنید.
InvalidParameter=یک پارامتر نامعتبر به خط فرمان ارسال شده است:%n%n%1
SetupAlreadyRunning=نصب کننده از قبل در حال اجراست.
WindowsVersionNotSupported=این برنامه از نسخه ویندوزی که بر روی کامپیوتر شما در حال اجراست پشتیبانی نمی‌کند.
WindowsServicePackRequired=این برنامه نیازمند %1 سرویس پک %2 یا بالاتر است.
NotOnThisPlatform=این برنامه روی %1 اجرا نمی‌شود.
OnlyOnThisPlatform=این برنامه باید بر روی %1 اجرا شود.
OnlyOnTheseArchitectures=این برنامه تنها می‌تواند بر روی نسخه های ویندوزی نصب شود که برای معماری های پردازنده زیر طراحی شده‌اند:%n%n%1
WinVersionTooLowError=این برنامه نیازمند %1 نسخه %2 یا بالاتر است.
WinVersionTooHighError=این برنامه نمی‌تواند بر روی %1 نسخه %2 یا بالاتر نصب شود.
AdminPrivilegesRequired=هنگام نصب این برنامه، شما باید به عنوان یک کاربر مدیر وارد سیستم شده باشید.
PowerUserPrivilegesRequired=در هنگام نصب این برنامه، شما باید به عنوان کاربر مدیر وارد سیستم شده باشید و یا اینکه عضو گروه Power Users باشید.
SetupAppRunningError=نصب کننده تشخیص داده است که %1 هم اکنون در حال اجراست.%n%nلطفاً اکنون تمام نمونه های آن را بسته، و سپس برای ادامه بر روی تایید، و یا برای خروج بر روی انصراف کلیک کنید.
UninstallAppRunningError=حذف کننده تشخیص داده است که %1 هم اکنون در حال اجراست.%n%nلطفاً اکنون تمام نمونه های آن را بسته، و سپس برای ادامه بر روی تایید، و یا برای خروج بر روی انصراف کلیک کنید.

; *** Startup questions
PrivilegesRequiredOverrideTitle=انتخاب نحوه نصب نصب کننده
PrivilegesRequiredOverrideInstruction=انتخاب نحوه نصب
PrivilegesRequiredOverrideText1=%1 را می‌توان برای تمامی کاربران (نیازمند دسترسی مدیر)، و یا تنها برای شما نصب کرد.
PrivilegesRequiredOverrideText2=%1 را می‌توان تنها برای شما، و یا تمامی کاربران (نیازمند دسترسی مدیر) نصب کرد.
PrivilegesRequiredOverrideAllUsers=نصب برای &تمامی کاربران
PrivilegesRequiredOverrideAllUsersRecommended=نصب برای &تمامی کاربران (پیشنهاد می‌شود)
PrivilegesRequiredOverrideCurrentUser=نصب تنها برای &من
PrivilegesRequiredOverrideCurrentUserRecommended=نصب تنها برای &من (پیشنهاد می‌شود)

; *** Misc. errors
ErrorCreatingDir=نصب کننده قادر به ایجاد پوشه "%1" نبود
ErrorTooManyFilesInDir=ایجاد یک فایل در پوشه "%1" به دلیل آنکه حاوی تعداد زیادی فایل است امکان پذیر نیست

; *** Setup common messages
ExitSetupTitle=خروج از نصب
ExitSetupMessage=نصب هنوز تموم نشده. اگه الان خارج بشی، برنامه نصب نمی‌شه.%n%nهر وقت خواستی می‌تونی دوباره اجراش کنی.%n%nخارج بشم؟
AboutSetupMenuItem=&درباره نصب کننده...
AboutSetupTitle=درباره نصب کننده
AboutSetupMessage=%1 %2%n%3%n%n%1 صفحه اصلی:%n%4
AboutSetupNote=
TranslatorNote=

; *** Buttons
ButtonBack=&قبلی
ButtonNext=&بعدی
ButtonInstall=&نصب
ButtonOK=باشه
ButtonCancel=انصراف
ButtonYes=&بله
ButtonYesToAll=بله برای &همه
ButtonNo=&نه
ButtonNoToAll=خی&ر برای همه
ButtonFinish=&تمام
ButtonBrowse=&انتخاب...
ButtonWizardBrowse=ا&نتخاب...
ButtonNewFolder=پوشه‌ی &جدید

; *** "Select Language" dialog messages
SelectLanguageTitle=زبان نصب
SelectLanguageLabel=نصب به چه زبونی باشه؟

; *** Common wizard text
ClickNext=برای ادامه «بعدی» رو بزن، یا برای خروج «انصراف» رو.
BeveledLabel=
BrowseDialogTitle=انتخاب پوشه
BrowseDialogLabel=یه پوشه از فهرست زیر انتخاب کن و «باشه» رو بزن.
NewFolderName=پوشه‌ی جدید

; *** "Welcome" wizard page
WelcomeLabel1=به [name] خوش اومدی
WelcomeLabel2=این [name/ver] را بر روی کامپیوتر شما نصب می‌کند.%n%nپیشنهاد می‌شود قبل از ادامه تمامی اپلیکیشن های دیگر را ببندید.

; *** "Password" wizard page
WizardPassword=گذرواژه
PasswordLabel1=این عملیات نصب با گذرواژه محافظت شده است.
PasswordLabel3=لطفاً گذرواژه را ارائه دهید، سپس برای ادامه بر روی بعدی کلیک کنید. گذرواژه ها حساس به حروف بزرگ و کوچک هستند.
PasswordEditLabel=&گذرواژه:
IncorrectPassword=گذرواژه وارد شده اشتباه است. لطفاً مجدداً تلاش کنید.

; *** "License Agreement" wizard page
WizardLicense=مجوز برنامه
LicenseLabel=لطفاً قبل از ادامه این متن رو بخون.
LicenseLabel3=لطفاً توافقنامه لایسنس زیر را مطالعه کنید. شما باید مفاد این توافقنامه را پیش از ادامه عملیات نصب بپذیرید.
LicenseAccepted=مجوز رو &قبول دارم
LicenseNotAccepted=مجوز رو قبول &ندارم

; *** "Information" wizard pages
WizardInfoBefore=اطلاعات
InfoBeforeLabel=لطفاً اطلاعات مهم زیر را قبل از ادامه مطالعه کنید.
InfoBeforeClickLabel=زمانی که آماده برای ادامه نصب هستید، بر روی بعدی کلیک کنید.
WizardInfoAfter=اطلاعات
InfoAfterLabel=لطفاً اطلاعات مهم زیر را قبل از ادامه مطالعه کنید.
InfoAfterClickLabel=زمانی که آماده برای ادامه نصب هستید، بر روی بعدی کلیک کنید.

; *** "User Information" wizard page
WizardUserInfo=اطلاعات کاربر
UserInfoDesc=لطفاً اطلاعات خود را وارد کنید.
UserInfoName=&نام کاربری:
UserInfoOrg=&سازمان:
UserInfoSerial=&شماره سریال:
UserInfoNameRequired=شما باید یک نام را وارد کنید.

; *** "Select Destination Location" wizard page
WizardSelectDir=جای نصب
SelectDirDesc=[name] کجا نصب بشه؟
SelectDirLabel3=[name] توی این پوشه نصب می‌شه.
SelectDirBrowseLabel=برای ادامه «بعدی» رو بزن. اگه پوشه‌ی دیگه‌ای می‌خوای، «انتخاب» رو بزن.
DiskSpaceGBLabel=حداقل [gb] گیگابایت جای خالی لازمه.
DiskSpaceMBLabel=حداقل [mb] مگابایت جای خالی لازمه.
CannotInstallToNetworkDrive=نصب کننده نمی‌تواند در یک درایو شبکه نصب را انجام دهد.
CannotInstallToUNCPath=نصب کننده نمی‌تواند در یک مسیر UNC نصب را انجام دهد.
InvalidPath=شما باید یک مسیر کامل همراه با حرف درایو را وارد کنید؛ به عنوان مثال:%n%nC:\App%n%nو یا یک مسیر UNC به شکل:%n%n\\server\share
InvalidDrive=این درایو وجود نداره یا در دسترس نیست. لطفاً یکی دیگه انتخاب کن.
DiskSpaceWarningTitle=فضای خالی دیسک کافی نیست
DiskSpaceWarning=نصب کننده به حداقل %1 کیلوبایت فضای خالی برای نصب نیاز دارد، اما درایو انتخاب شده فقط %2 کیلوبایت در دسترس دارد.%n%nآیا به هر حال مایل به ادامه هستید؟
DirNameTooLong=اسم پوشه یا مسیرش خیلی طولانیه.
InvalidDirName=اسم پوشه درست نیست.
BadDirName32=اسم پوشه نمی‌تونه این نشونه‌ها رو داشته باشه:%n%n%1
DirExistsTitle=پوشه از قبل وجود دارد
DirExists=این پوشه:%n%n%1%n%nاز قبل وجود دارد. آیا به هر حال مایل به نصب در آن پوشه هستید؟
DirDoesntExistTitle=پوشه وجود ندارد
DirDoesntExist=این پوشه:%n%n%1%n%nوجود ندارد. آیا مایل به ساختن آن هستید؟

; *** "Select Components" wizard page
WizardSelectComponents=انتخاب اجزاء
SelectComponentsDesc=کدام اجزاء باید نصب شوند؟
SelectComponentsLabel2=اجزایی که مایل به نصب آن‌ها هستید را انتخاب کنید؛ اجزایی که نمی‌خواهید نصب کنید را از حالت انتخاب بردارید. زمانی که آماده برای ادامه بودید بر روی بعدی کلیک کنید.
FullInstallation=نصب کامل
; if possible don't translate 'Compact' as 'Minimal' (I mean 'Minimal' in your language)
CompactInstallation=نصب فشرده
CustomInstallation=نصب سفارشی
NoUninstallWarningTitle=اجزاء وجود دارند
NoUninstallWarning=نصب کننده تشخیص داده است که اجزاء زیر از قبل بر روی کامپیوتر شما نصب شده است:%n%n%1%n%nبرداشتن انتخاب این اجزاء آن‌ها را حذف نمی‌کند.%n%nآیا به هر حال مایل به ادامه هستید؟
ComponentSize1=%1 کیلوبایت
ComponentSize2=%1 مگابایت
ComponentsDiskSpaceGBLabel=انتخاب فعلی به حداقل [gb] گیگابایت فضای دیسک نیاز دارد.
ComponentsDiskSpaceMBLabel=انتخاب فعلی به حداقل [mb] مگابایت فضای دیسک نیاز دارد.

; *** "Select Additional Tasks" wizard page
WizardSelectTasks=چند انتخاب دیگه
SelectTasksDesc=دیگه چه کارهایی انجام بشه؟
SelectTasksLabel2=هر کدوم رو می‌خوای موقع نصب [name] انجام بشه انتخاب کن و «بعدی» رو بزن.

; *** "Select Start Menu Folder" wizard page
WizardSelectProgramGroup=انتخاب پوشه منوی استارت
SelectStartMenuFolderDesc=نصب کننده در کجا باید میانبر های برنامه را قرار دهد؟
SelectStartMenuFolderLabel3=نصب کننده میانبر های برنامه را در پوشه زیر در منوی استارت ایجاد خواهد کرد.
SelectStartMenuFolderBrowseLabel=برای ادامه، بر روی بعدی کلیک کنید. اگر مایل به انتخاب پوشه دیگری هستید، بر روی مرور کلیک کنید.
MustEnterGroupName=شما باید یک نام پوشه را وارد کنید.
GroupNameTooLong=نام پوشه یا مسیر بسیار طولانی است.
InvalidGroupName=نام پوشه صحیح نیست.
BadGroupName=نام پوشه نمی‌تواند حاوی هر یک از کاراکتر های زیر باشد:%n%n%1
NoProgramGroupCheck2=پوشه‌ای در منوی استارت ایجاد &نشود

; *** "Ready to Install" wizard page
WizardReady=آماده‌ی نصب
ReadyLabel1=همه‌چیز برای نصب [name] آماده‌ست.
ReadyLabel2a=برای شروع «نصب» رو بزن. اگه می‌خوای چیزی رو عوض کنی، «قبلی» رو بزن.
ReadyLabel2b=برای شروع «نصب» رو بزن.
ReadyMemoUserInfo=اطلاعات کاربر:
ReadyMemoDir=جای نصب:
ReadyMemoType=نوع نصب:
ReadyMemoComponents=اجزاء انتخاب شده:
ReadyMemoGroup=پوشه منوی استارت:
ReadyMemoTasks=انتخاب‌های دیگه:

; *** TDownloadWizardPage wizard page and DownloadTemporaryFile
DownloadingLabel2=در حال دانلود فایل ها...
ButtonStopDownload=&توقف دانلود
StopDownload=آیا مطمئن هستید که می‌خواهید دانلود را متوقف کنید؟
ErrorDownloadAborted=دانلود متوقف شد
ErrorDownloadFailed=دانلود ناموفق: %1 %2
ErrorDownloadSizeFailed=دریافت حجم ناموفق: %1 %2
ErrorProgress=پیشرفت نامعتبر: %1 از %2
ErrorFileSize=اندازه فایل نامعتبر: مورد انتظار %1، پیدا شده %2

; *** TExtractionWizardPage wizard page and ExtractArchive
ExtractingLabel=در حال استخراج فایل ها...
ButtonStopExtraction=&توقف استخراج
StopExtraction=آیا مطمئن هستید که می‌خواهید استخراج را متوقف کنید؟
ErrorExtractionAborted=استخراج متوقف شد
ErrorExtractionFailed=استخراج ناموفق: %1

; *** Archive extraction failure details
ArchiveIncorrectPassword=گذرواژه اشتباه است
ArchiveIsCorrupted=فایل فشرده آسیب دیده است
ArchiveUnsupportedFormat=فرمت فایل فشرده پشتیبانی نمی‌شود

; *** "Preparing to Install" wizard page
WizardPreparing=آماده شدن برای نصب
PreparingDesc=[name] داره برای نصب آماده می‌شه.
PreviousInstallNotCompleted=نصب/حذف برنامه قبلی تکمیل نشده است. شما باید کامپیوتر خود را برای تکمیل آن عملیات نصب مجدداً راه‌اندازی کنید.%n%nپس از راه‌اندازی مجدد کامپیوتر خود، نصب کننده را مجدداً برای تکمیل عملیات نصب [name] اجرا کنید.
CannotContinue=نصب نمی‌تونه ادامه پیدا کنه. برای خروج «انصراف» رو بزن.
ApplicationsFound=اپلیکیشن های زیر در حال استفاده از فایل هایی هستند که نیازمند به‌روزرسانی توسط نصب کننده هستند. پیشنهاد می‌شود به نصب کننده اجازه دهید تا این اپلیکیشن ها به صورت خودکار بسته شوند.
ApplicationsFound2=اپلیکیشن های زیر در حال استفاده از فایل هایی هستند که نیازمند به‌روزرسانی توسط نصب کننده هستند. پیشنهاد می‌شود به نصب کننده اجازه دهید تا این اپلیکیشن ها به صورت خودکار بسته شوند. پس از پایان نصب، نصب کننده تلاش می‌کند تا این اپلیکیشن ها را مجدداً اجرا کند.
CloseApplications=بستن &خودکار اپلیکیشن ها
DontCloseApplications=اپلیکیشن ها بسته &نشوند
ErrorCloseApplications=نصب کننده قادر به بستن خودکار تمام اپلیکیشن ها نبود. پیشنهاد می‌شود تمام اپلیکیشن هایی که از فایل هایی که نیازمند به‌روزرسانی توسط نصب کننده هستند استفاده می‌کنند را قبل از ادامه ببندید.
PrepareToInstallNeedsRestart=نصب کننده باید کامپیوتر شما را مجدداً راه‌اندازی کند. پس از راه‌اندازی مجدد کامپیوتر شما، نصب کننده را برای تکمیل عملیات نصب [name] مجدداً اجرا کنید.%n%nآیا هم اکنون مایل به راه‌اندازی مجدد هستید؟

; *** "Installing" wizard page
WizardInstalling=در حال نصب
InstallingLabel=یه لحظه صبر کن تا [name] نصب بشه.

; *** "Setup Completed" wizard page
FinishedHeadingLabel=نصب [name] تموم شد
FinishedLabelNoIcons=نصب کننده، عملیات نصب [name] را بر روی کامپیوتر شما به پایان رساند.
FinishedLabel=نصب کننده، عملیات نصب [name] را بر روی کامپیوتر شما به پایان رساند. اپلیکیشن می‌تواند با انتخاب میانبر های نصب شده اجرا شود.
ClickFinish=برای بستن این پنجره «تمام» رو بزن.
FinishedRestartLabel=برای تکمیل عملیات نصب [name]، نصب کننده باید کامپیوتر شما را مجدداً راه‌اندازی کند. آیا هم اکنون مایل به راه‌اندازی مجدد هستید؟
FinishedRestartMessage=برای تکمیل عملیات نصب [name]، نصب کننده باید کامپیوتر شما را مجدداً راه‌اندازی کند.%n%nآیا هم اکنون مایل به راه‌اندازی مجدد هستید؟
ShowReadmeCheck=بله، مایل به مشاهده فایل README هستم
YesRadio=&بله، هم اکنون کامپیوتر مجدداً راه‌اندازی شود
NoRadio=&خیر، بعداً خودم کامپیوتر را مجدداً راه‌اندازی خواهم کرد
; used for example as 'Run MyProg.exe'
RunEntryExec=اجرای %1
; used for example as 'View Readme.txt'
RunEntryShellExec=مشاهده‌ی %1

; *** "Setup Needs the Next Disk" stuff
ChangeDiskTitle=نصب کننده به دیسک بعدی نیاز دارد
SelectDiskLabel2=لطفاً دیسک %1 را وارد کرده و بر روی تایید کلیک کنید.%n%nدر صورتی که فایل های روی این دیسک در پوشه‌ای غیر از پوشه نمایش داده شده زیر قابل پیدا شدن است، مسیر صحیح را وارد کرده و یا بر روی مرور کلیک کنید.
PathLabel=&مسیر:
FileNotInDir2=فایل "%1" در مسیر "%2" پیدا نشد. لطفاً دیسک صحیح را وارد کرده و یا یک پوشه دیگر را انتخاب کنید.
SelectDirectoryLabel=لطفاً محل دیسک بعدی را تعیین کنید.

; *** Installation phase messages
SetupAborted=نصب کامل نشد.%n%nلطفاً مشکل رو برطرف کن و دوباره اجراش کن.
AbortRetryIgnoreSelectAction=چی‌کار کنم؟
AbortRetryIgnoreRetry=&تلاش مجدد
AbortRetryIgnoreIgnore=&نادیده گرفتن خطا و ادامه
AbortRetryIgnoreCancel=انصراف از نصب
RetryCancelSelectAction=چی‌کار کنم؟
RetryCancelRetry=&تلاش مجدد
RetryCancelCancel=انصراف

; *** Installation status messages
StatusClosingApplications=در حال بستن اپلیکیشن ها...
StatusCreateDirs=در حال ساختن پوشه‌ها...
StatusExtractFiles=در حال کپی فایل‌ها...
StatusDownloadFiles=در حال دانلود فایل ها...
StatusCreateIcons=در حال ساختن میانبرها...
StatusCreateIniEntries=در حال ایجاد ورودی های INI...
StatusCreateRegistryEntries=در حال ثبت در ویندوز...
StatusRegisterFiles=در حال ثبت فایل ها...
StatusSavingUninstall=در حال ذخیره‌ی اطلاعات حذف...
StatusRunProgram=در حال تموم کردن نصب...
StatusRestartingApplications=در حال راه‌اندازی مجدد اپلیکیشن ها...
StatusRollback=در حال برگردوندن تغییرات...

; *** Misc. errors
ErrorInternal2=خطای داخلی: %1
ErrorFunctionFailedNoCode=%1 ناموفق
ErrorFunctionFailed=%1 ناموفق؛ کد %2
ErrorFunctionFailedWithMessage=%1 ناموفق؛ کد %2.%n%3
ErrorExecutingProgram=خطا در اجرای فایل:%n%1

; *** Registry errors
ErrorRegOpenKey=خطا در باز کردن کلید ریجستری:%n%1\%2
ErrorRegCreateKey=خطا در ایجاد کلید ریجستری:%n%1\%2
ErrorRegWriteKey=خطا در نوشتن در کلید ریجستری:%n%1\%2

; *** INI errors
ErrorIniEntry=خطا در ایجاد ورودی INI در فایل "%1".

; *** File copying errors
FileAbortRetryIgnoreSkipNotRecommended=&پرش از این فایل (پیشنهاد نمی‌شود)
FileAbortRetryIgnoreIgnoreNotRecommended=&نادیده گرفتن خطا و ادامه (پیشنهاد نمی‌شود)
SourceIsCorrupted=فایل منبع آسیب دیده است
SourceDoesntExist=فایل منبع "%1" وجود ندارد
SourceVerificationFailed=اعتبار سنجی فایل منبع ناموفق: %1
VerificationSignatureDoesntExist=فایل امضاء "%1" وجود ندارد
VerificationSignatureInvalid=فایل امضاء "%1" نامعتبر است
VerificationKeyNotFound=فایل امضاء "%1" از کلیدی ناشناخته استفاده می‌کند
VerificationFileNameIncorrect=نام فایل اشتباه است
VerificationFileTagIncorrect=تگ فایل اشتباه است
VerificationFileSizeIncorrect=اندازه فایل اشتباه است
VerificationFileHashIncorrect=هش فایل اشتباه است
ExistingFileReadOnly2=فایل موجود به دلیل فقط-خواندنی بودن قابل جایگزینی نیست.
ExistingFileReadOnlyRetry=&حذف خصوصیت فقط-خواندنی و تلاش مجدد
ExistingFileReadOnlyKeepExisting=&نگه‌داشتن فایل موجود
ErrorReadingExistingDest=در هنگام تلاش برای خواندن فایل موجود خطایی رخ داده است:
FileExistsSelectAction=انتخاب عمل
FileExists2=فایل از قبل وجود دارد.
FileExistsOverwriteExisting=&بازنویسی فایل موجود
FileExistsKeepExisting=&نگه‌داشتن فایل موجود
FileExistsOverwriteOrKeepAll=&این کار برای تداخل های بعدی نیز انجام شود
ExistingFileNewerSelectAction=انتخاب عمل
ExistingFileNewer2=فایل موجود از فایلی که نصب کننده در تلاش برای نصب آن است جدیدتر است.
ExistingFileNewerOverwriteExisting=&بازنویسی فایل موجود
ExistingFileNewerKeepExisting=&نگه‌داشتن فایل موجود (پیشنهاد می‌شود)
ExistingFileNewerOverwriteOrKeepAll=&این کار برای تداخل های بعدی نیز انجام شود
ErrorChangingAttr=در هنگام تلاش برای تغییر خصوصیت فایل موجود خطایی رخ داده است:
ErrorCreatingTemp=در هنگام تلاش برای ایجاد یک فایل در پوشه مقصد خطایی رخ داده است:
ErrorReadingSource=در هنگام تلاش برای خواندن فایل منبع خطایی رخ داده است:
ErrorCopying=در هنگام تلاش برای کپی فایل خطایی رخ داده است:
ErrorDownloading=در هنگام تلاش برای دانلود فایل خطایی رخ داده است:
ErrorExtracting=در هنگام تلاش برای استخراج فایل فشرده خطایی رخ داده است:
ErrorReplacingExistingFile=در هنگام تلاش برای جایگزینی فایل موجود خطایی رخ داده است:
ErrorRestartReplace=RestartReplace ناموفق بود:
ErrorRenamingTemp=در هنگام تلاش برای تغییر نام یک فایل در پوشه مقصد خطایی رخ داده است:
ErrorRegisterServer=قادر به ثبت DLL/OCX نبود: %1
ErrorRegSvr32Failed=RegSvr32 با کد خروج %1 ناموفق بود
ErrorRegisterTypeLib=قادر به ثبت کتابخانه نوع نبود: %1

; *** Uninstall display name markings
; used for example as 'My Program (32-bit)'
UninstallDisplayNameMark=%1 (%2)
; used for example as 'My Program (32-bit, All users)'
UninstallDisplayNameMarks=%1 (%2، %3)
UninstallDisplayNameMark32Bit=32-بیت
UninstallDisplayNameMark64Bit=64-بیت
UninstallDisplayNameMarkAllUsers=تمامی کاربران
UninstallDisplayNameMarkCurrentUser=کاربر فعلی

; *** Post-installation errors
ErrorOpeningReadme=در هنگام تلاش برای باز کردن فایل README خطایی رخ داده است.
ErrorRestartingComputer=نصب کننده قادر به راه‌اندازی مجدد کامپیوتر نبود. لطفاً این کار را به صورت دستی انجام دهید.

; *** Uninstaller messages
UninstallNotFound=فایل "%1" وجود ندارد. حذف امکان پذیر نیست.
UninstallOpenError=امکان باز کردن فایل "%1" وجود ندارد. حذف امکان پذیر نیست
UninstallUnsupportedVer=فایل لاگ حذف "%1" در فرمتی قرار دارد که توسط این نسخه از حذف کننده قابل شناسایی نیست. حذف امکان پذیر نیست
UninstallUnknownEntry=با یک ورودی ناشناخته (%1) در فایل لاگ حذف مواجه شده است
ConfirmUninstall=مطمئنی می‌خوای %1 رو حذف کنی؟
UninstallOnlyOnWin64=این برنامه نصب شده تنها در ویندوز 64-بیت قابل حذف است.
OnlyAdminCanUninstall=این برنامه نصب شده تنها توسط یک کاربر دارای دسترسی مدیر قابل حذف است.
UninstallStatusLabel=یه لحظه صبر کن تا %1 حذف بشه.
UninstalledAll=%1 از این کامپیوتر حذف شد.
UninstalledMost=%1 حذف شد.%n%nبعضی فایل‌ها حذف نشدن. خودت می‌تونی پاکشون کنی.
UninstalledAndNeedsRestart=برای تکمیل حذف %1 کامپیوتر شما باید مجدداً راه‌اندازی شود.%n%nآیا مایل هستید هم اکنون مجدداً راه‌اندازی شود؟
UninstallDataCorrupted=فایل "%1" آسیب دیده است. حذف امکان پذیر نیست

; *** Uninstallation phase messages
ConfirmDeleteSharedFileTitle=حذف فایل اشتراکی؟
ConfirmDeleteSharedFile2=سیستم نشان می‌دهد که فایل اشتراکی زیر توسط هیچ برنامه دیگری در حال استفاده نیست. آیا مایل هستید که حذف کننده این فایل اشتراکی را حذف کند؟%n%nاگر برنامه‌هایی هنوز از این فایل استفاده می‌کنند، با حذف این فایل این برنامه‌ها ممکن است به درستی کار نکنند. اگر مطمئن نیستید، خیر را انتخاب کنید. نگه‌داشتن فایل بر روی سیستم شما هیچ آسیبی نمی‌رساند.
SharedFileNameLabel=نام فایل:
SharedFileLocationLabel=محل:
WizardUninstalling=حذف برنامه
StatusUninstalling=در حال حذف %1...

; *** Shutdown block reasons
ShutdownBlockReasonInstallingApp=در حال نصب %1.
ShutdownBlockReasonUninstallingApp=در حال حذف %1.

; The custom messages below aren't used by Setup itself, but if you make
; use of them in your scripts, you'll want to translate them.

[CustomMessages]

NameAndVersion=%1 نسخه %2
AdditionalIcons=میانبرها:
CreateDesktopIcon=یه میانبر روی &دسکتاپ بساز
CreateQuickLaunchIcon=ایجاد یک میانبر اجرای &سریع
ProgramOnTheWeb=%1 بر روی وب
UninstallProgram=حذف %1
LaunchProgram=اجرای %1
AssocFileExtension=&اختصاص دادن %1 به پسوند فایل %2
AssocingFileExtension=در حال اختصاص %1 به پسوند فایل %2...
AutoStartProgramGroupDescription=آغاز به کار:
AutoStartProgram=شروع خودکار %1
AddonHostProgramNotFound=%1 در پوشه انتخاب شده یافت نشد.%n%nآیا به هر حال مایل به ادامه هستید؟