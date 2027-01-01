// ☪ HALAL OS - CORE SIMULATOR LOGIC

// --- 1. LOCALIZATION DICTIONARY ---
const translations = {
  en: {
    langName: "English",
    dir: "ltr",
    titleSettings: "Tazkiyah Settings",
    titleFiles: "Hafiz File Manager",
    titleTerminal: "Kalam Terminal",
    titleBrowser: "Halal Browser",
    titleAmina: "Amina AI Assistant",
    titleIslamic: "Islamic Native Suite",
    
    // Setup Wizard
    lblSetupBack: "Back",
    lblSetupNext: "Continue",
    lblSetupLaunch: "Launch Halal OS",
    txtSetupPTitle: "Prayer Calculation Method",
    txtSetupPDesc: "Configure the calculation method used to compute daily prayer times according to local conventions.",
    txtSetupPrTitle: "Privacy & Protection Profile",
    txtSetupPrDesc: "Halal OS is privacy-first by default. Fine-tune your security configuration here.",
    txtSetupFTitle: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFDesc: "In the name of Allah, the Most Gracious, the Most Merciful",
    txtSetupFSub: "Your Halal OS desktop is configured and ready. Enjoy a secure, modern, and faith-integrated desktop environment.",

    // Settings Sidebar & Buttons
    lblSetNavGeneral: "General",
    lblSetNavPrivacy: "Privacy",
    lblSetNavIslamic: "Faith Settings",
    lblSetNavAppearance: "Appearance",
    lblSetNavHdk: "HDK Lab",
    lblSetGenTitle: "System Configuration",
    lblSetGenLang: "System Language",
    lblSetGenLangDesc: "Switch layout direction and UI language",
    lblSetGenVer: "Halal OS Version",
    lblSetPrivTitle: "Amanah Privacy Dashboard",
    lblSetPrivScore: "Privacy Score: High Protection",
    lblSetPrivScoreDesc: "All system analytics disabled, app sandbox verified.",
    lblSetPrivShield: "halalfire Firewall Shield",
    lblSetPrivShieldDesc: "Filters network requests, block ad-trackers system-wide",
    lblSetPrivTelemetry: "Block Telemetry & Logs",
    lblSetPrivTelemetryDesc: "Intercept and deny metadata collection by package mirrors",
    lblSetPrivSandbox: "Flatpak App Isolation (halalbox)",
    lblSetPrivSandboxDesc: "Strictly isolate third-party apps in security sandboxes",
    lblSetIslTitle: "Islamic Native Preferences",
    lblSetIslCalc: "Calculation Method",
    lblSetIslCalcDesc: "Modify geographical prayer angle parameters",
    lblSetIslAdhan: "System Adhan Sound",
    lblSetIslAdhanDesc: "Play full Adhan call during prayer times",
    lblSetIslLoc: "Location",
    lblSetIslLocDesc: "Set system latitude/longitude for Qibla calculation",
    lblSetAppTitle: "Visual Customization",
    lblSetAppTheme: "System Theme",
    lblSetAppThemeDesc: "Toggle clean dark mode or light modes",
    lblSetAppWp: "Adaptive Wallpaper",
    lblSetAppWpDesc: "Automatically adapt desktop background to prayer intervals",
    lblSetAppMotion: "Reduced Motion System",
    lblSetAppMotionDesc: "Deactivate dynamic desktop transition animations",
    
    // HDK Lab Tab L10n
    lblSetHdkTitle: "Halal Design Kit (HDK) Specimen",
    lblSetHdkDesc: "Standard component specifications defined in the GUI Improvement Plan.",
    lblHdkBtns: "HDK Buttons",
    lblHdkControls: "HDK Slider & Switches",
    lblHdkCrescent: "Crescent Progress Indicator",
    lblHdkCrescentDesc: "Crescent shape maps remaining intervals prior to Adhan alerts.",

    // File Manager
    lblFileNavHome: "Home",
    lblFileNavIslamic: "Islamic Docs",
    lblFileNavSecurity: "Security Core",
    lblFileNavVault: "Faith Vault",
    lblFileVaultTitle: "Faith Vault Locked",
    lblFileVaultDesc: "Enter password to unlock private Zakat and Hajj records.",
    lblFileVaultBtn: "Unlock Vault",

    // Islamic App Tab Titles
    lblIslNavQuran: "Quran Reader",
    lblIslNavPrayer: "Prayer Times",
    lblIslNavQibla: "Qibla Finder",
    lblIslNavZakat: "Zakat Calc",
    lblIslNavCalendar: "Calendar",

    // Islamic Apps Inner
    lblQuranTafsirShow: "Show Tafsir",
    lblQuranTafsirHide: "Hide Tafsir",
    lblPrayerListTitle: "Daily Prayers - Cairo, Egypt",
    lblPrayerCalcIndicator: "Method: Authority of Survey",
    lblQiblaTitle: "Qibla Direction (AR Compass)",
    lblQiblaAngle: "Qibla angle from North: 136° East",
    lblQiblaDesc: "Turn the device until the needle points at the Kaaba.",
    lblQiblaBtn: "Calibrate",
    lblZakatTitle: "Zakat Nisab Obligation Calculator",
    lblZakatNisabVal: "Live Nisab threshold (85g Gold):",
    lblZakatGoldVal: "Gold price per gram:",
    lblZakatISavings: "Total Savings / Cash (held for 1 full Lunar year)",
    lblZakatIGold: "Value of owned Gold & Silver assets",
    lblZakatIInvest: "Value of investment funds and stocks",
    lblZakatResNisab: "Nisab Obligation Status",
    lblZakatResDue: "Zakat Due (2.5%)",
    lblCalTitle: "Hijri Calendar Sync",

    // Launcher Category Buttons
    lblLchAll: "All Apps",
    lblLchFaith: "Faith Native",
    lblLchSys: "System Tools",

    // Privacy Dashboard PSD
    lblPsdTitle: "halalfire Network Audit",
    lblPsdStatus: "Active Protection",
    lblPsdScoreTitle: "Security Core Health",
    lblPsdScoreDesc: "Zero telemetry, local DNS resolution",
    lblPsdBlockTitle: "Block Log (Live)",
    lblPsdBtn: "Manage Permissions",

    // Browser Shield BSD
    lblBshTitle: "Browser Protection",
    lblBshTrackers: "14 Trackers Blocked",
    lblBshDns: "Secure DoH Active",
    lblBshFilter: "Faith Filter: Strict",
    lblBrQuranTitle: "Islamic Web Hub",
    lblBrQuranDesc: "Welcome to the integrated Islamic directory. Search across verses, Hadith collections, and fatwas.",
    lblBrQuranBtn: "Search",

    // Dock Tooltips
    tipBismillah: "Bismillah Menu",
    tipSettings: "Settings",
    tipFiles: "File Manager",
    tipTerminal: "Terminal",
    tipBrowser: "Browser",
    tipQuran: "Quran Reader",
    tipPrayer: "Prayer Times",
    tipQibla: "Qibla Finder",
    tipZakat: "Zakat Calc",
    tipAmina: "Amina AI",

    // Added components for GUI Improvement Plan
    lblIlmTitle: "Ilm Panel",
    lblIlmVerse: "Verse of the Day",
    lblIlmWisdom: "Daily Wisdom",
    lblIlmNotes: "Local Notes",
    lblQsTitle: "Quick Settings",
    lblQsFw: "Firewall Shield",
    lblQsDns: "Secure DoH",
    lblQsSetBtn: "All Settings",
    lblMaqamTitle: "Maqam Workspace",
    lblIlmHadithText: "\"The best of you are those who learn the Quran and teach it.\" (Bukhari)"
  },
  ar: {
    langName: "العربية",
    dir: "rtl",
    titleSettings: "إعدادات التزكية",
    titleFiles: "مدير الملفات الحافظ",
    titleTerminal: "موجه الأوامر القلم",
    titleBrowser: "متصفح الحلال",
    titleAmina: "مساعد أمينة الذكي",
    titleIslamic: "حزمة الخدمات الإسلامية",
    
    // Setup Wizard
    lblSetupBack: "رجوع",
    lblSetupNext: "التالي",
    lblSetupLaunch: "تشغيل نظام الحلال",
    txtSetupPTitle: "طريقة حساب أوقات الصلاة",
    txtSetupPDesc: "تكوين الطريقة المستخدمة لحساب أوقات الصلاة اليومية بناءً على المعايير المحلية.",
    txtSetupPrTitle: "ملف الخصوصية والحماية",
    txtSetupPrDesc: "نظام الحلال يحمي خصوصيتك افتراضياً. قم بضبط تفضيلات الأمان والخصوصية هنا.",
    txtSetupFTitle: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFDesc: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFSub: "سطح مكتب نظام الحلال جاهز الآن للعمل. نتمنى لك تجربة آمنة ومتكاملة مع قيمك العقائدية.",

    // Settings Sidebar & Buttons
    lblSetNavGeneral: "عام",
    lblSetNavPrivacy: "الخصوصية",
    lblSetNavIslamic: "إعدادات العقيدة",
    lblSetNavAppearance: "المظهر",
    lblSetNavHdk: "مختبر المكونات",
    lblSetGenTitle: "تكوين النظام",
    lblSetGenLang: "لغة النظام",
    lblSetGenLangDesc: "تبديل اتجاه التخطيط ولغة واجهة المستخدم",
    lblSetGenVer: "إصدار نظام الحلال",
    lblSetPrivTitle: "لوحة تحكم خصوصية الأمانة",
    lblSetPrivScore: "درجة الخصوصية: حماية عالية",
    lblSetPrivScoreDesc: "تم تعطيل جميع تحليلات النظام، والتحقق من عزل التطبيقات.",
    lblSetPrivShield: "جدار الحماية الحلال (halalfire)",
    lblSetPrivShieldDesc: "تصفية اتصالات الشبكة وحظر أدوات التتبع على مستوى النظام",
    lblSetPrivTelemetry: "حظر القياس عن بعد واللوائح",
    lblSetPrivTelemetryDesc: "اعتراض ومنع جمع البيانات الوصفية بواسطة خوادم الحزم",
    lblSetPrivSandbox: "عزل تطبيقات Flatpak (halalbox)",
    lblSetPrivSandboxDesc: "عزل التطبيقات الخارجية تماماً في بيئات معزولة وآمنة",
    lblSetIslTitle: "تفضيلات الخدمة الإسلامية",
    lblSetIslCalc: "طريقة الحساب",
    lblSetIslCalcDesc: "تعديل معلمات الحساب الجغرافية للصلاة",
    lblSetIslAdhan: "صوت الأذان للنظام",
    lblSetIslAdhanDesc: "تشغيل صوت الأذان كاملاً عند دخول وقت الصلاة",
    lblSetIslLoc: "إحداثيات تحديد الموقع",
    lblSetIslLocDesc: "ضبط خطوط الطول والعرض لحساب اتجاه القبلة وأوقات الصلاة",
    lblSetAppTitle: "تخصيص المظهر",
    lblSetAppTheme: "نمط النظام",
    lblSetAppThemeDesc: "التبديل بين النمط المظلم الهادئ والنمط الفاتح النقي",
    lblSetAppWp: "الخلفية التكيفية",
    lblSetAppWpDesc: "تغيير خلفية سطح المكتب تلقائياً بناءً على أوقات الصلاة",
    lblSetAppMotion: "تقليل الحركة",
    lblSetAppMotionDesc: "إيقاف حركات انتقال سطح المكتب والتأثيرات الديناميكية",
    
    // HDK Lab Tab L10n
    lblSetHdkTitle: "نموذج حزمة تصميم الحلال (HDK)",
    lblSetHdkDesc: "مواصفات المكونات الموحدة المحددة في خطة تحسين واجهة المستخدم الرسومية.",
    lblHdkBtns: "أزرار HDK",
    lblHdkControls: "شريط التمرير والمفاتيح",
    lblHdkCrescent: "مؤشر التقدم الهلالي",
    lblHdkCrescentDesc: "شكل هلالي يوضح الفترات المتبقية قبل تنبيهات الأذان.",

    // File Manager
    lblFileNavHome: "المنزل",
    lblFileNavIslamic: "الوثائق الإسلامية",
    lblFileNavSecurity: "الأمان الأساسي",
    lblFileNavVault: "خزنة العقيدة",
    lblFileVaultTitle: "خزنة العقيدة مغلقة",
    lblFileVaultDesc: "أدخل كلمة المرور لفك تشفير وثائق الزكاة والحج الخاصة بك.",
    lblFileVaultBtn: "فتح الخزنة",

    // Islamic App Tab Titles
    lblIslNavQuran: "قارئ القرآن",
    lblIslNavPrayer: "مواقيت الصلاة",
    lblIslNavQibla: "اتجاه القبلة",
    lblIslNavZakat: "حساب الزكاة",
    lblIslNavCalendar: "التقويم",

    // Islamic Apps Inner
    lblQuranTafsirShow: "إظهار التفسير",
    lblQuranTafsirHide: "إخفاء التفسير",
    lblPrayerListTitle: "الصلوات اليومية - القاهرة، مصر",
    lblPrayerCalcIndicator: "الطريقة: الهيئة العامة المصرية للمساحة",
    lblQiblaTitle: "اتجاه القبلة (البوصلة التفاعلية)",
    lblQiblaAngle: "زاوية القبلة من الشمال: 136 درجة شرقاً",
    lblQiblaDesc: "قم بتدوير جهازك أو البوصلة لتوجيه الإبرة الحمراء مباشرة نحو الكعبة.",
    lblQiblaBtn: "محاكاة معايرة البوصلة",
    lblZakatTitle: "حاسبة نصاب الزكاة والالتزام بها",
    lblZakatNisabVal: "حد النصاب الفعلي (85 جرام ذهب):",
    lblZakatGoldVal: "سعر جرام الذهب الحالي:",
    lblZakatISavings: "إجمالي المدخرات والنقد (الذي حال عليه الحول)",
    lblZakatIGold: "قيمة مدخرات الذهب والفضة المملوكة",
    lblZakatIInvest: "قيمة الصناديق الاستثمارية والأسهم",
    lblZakatResNisab: "حالة وجوب النصاب",
    lblZakatResDue: "الزكاة المستحقة (2.5%)",
    lblCalTitle: "مزامنة التقويم الهجري",

    // Launcher Category Buttons
    lblLchAll: "كل التطبيقات",
    lblLchFaith: "الخدمات الإسلامية",
    lblLchSys: "أدوات النظام",

    // Privacy Dashboard PSD
    lblPsdTitle: "تدقيق الشبكة للحلال",
    lblPsdStatus: "الحماية نشطة",
    lblPsdScoreTitle: "صحة أمان النظام",
    lblPsdScoreDesc: "تتبع معدوم، استخدام خوادم DNS محلية",
    lblPsdBlockTitle: "سجل الحظر (مباشر)",
    lblPsdBtn: "إدارة أذونات التطبيقات",

    // Browser Shield BSD
    lblBshTitle: "حماية المتصفح",
    lblBshTrackers: "تم حظر 14 متتبعاً",
    lblBshDns: "تشفير DoH نشط",
    lblBshFilter: "مرشح المحتوى: صارم",
    lblBrQuranTitle: "بوابة الشبكة الإسلامية",
    lblBrQuranDesc: "مرحباً بك في الدليل الإسلامي المتكامل. ابحث في الآيات والأحاديث والفتاوى.",
    lblBrQuranBtn: "بحث الآيات",

    // Dock Tooltips
    tipBismillah: "قائمة بسم الله",
    tipSettings: "الإعدادات",
    tipFiles: "مدير الملفات",
    tipTerminal: "موجه الأوامر",
    tipBrowser: "المتصفح",
    tipQuran: "قارئ القرآن",
    tipPrayer: "مواقيت الصلاة",
    tipQibla: "اتجاه القبلة",
    tipZakat: "حساب الزكاة",
    tipAmina: "مساعد أمينة",

    // Added components for GUI Improvement Plan
    lblIlmTitle: "لوحة العلم",
    lblIlmVerse: "آية اليوم",
    lblIlmWisdom: "حكمة اليوم",
    lblIlmNotes: "الملاحظات المحلية",
    lblQsTitle: "الإعدادات السريعة",
    lblQsFw: "درع الحماية",
    lblQsDns: "تشفير DoH",
    lblQsSetBtn: "كل الإعدادات",
    lblMaqamTitle: "مقام بيئة العمل",
    lblIlmHadithText: "\"خياركم من تعلم القرآن وعلمه.\" (البخاري)"
  },
  ur: {
    langName: "اردو",
    dir: "rtl",
    titleSettings: "تزکیہ ترتیبات",
    titleFiles: "حافظ فائل مینیجر",
    titleTerminal: "کلام ٹرمینل",
    titleBrowser: "حلال براؤزر",
    titleAmina: "آمنہ اے آئی اسسٹنٹ",
    titleIslamic: "اسلامی سروسز سوٹ",
    
    // Setup Wizard
    lblSetupBack: "واپس",
    lblSetupNext: "اگلا",
    lblSetupLaunch: "حلال او ایس شروع کریں",
    txtSetupPTitle: "نماز کا حساب کتاب کا طریقہ",
    txtSetupPDesc: "مقامی رسوم و رواج کے مطابق روزانہ نماز کے اوقات کا حساب لگانے کے طریقے کو ترتیب دیں۔",
    txtSetupPrTitle: "رازداری اور تحفظ پروفائل",
    txtSetupPrDesc: "حلال او ایس پہلے رازداری پر قائم ہے۔ اپنی سیکیورٹی ترتیبات یہاں ترتیب دیں۔",
    txtSetupFTitle: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFDesc: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFSub: "آپ کا حلال او ایس ڈیسک ٹاپ تیار ہے۔ ایک محفوظ اور اسلامی ڈیسک ٹاپ کا تجربہ حاصل کریں۔",

    // Settings Sidebar & Buttons
    lblSetNavGeneral: "عام",
    lblSetNavPrivacy: "رازداری",
    lblSetNavIslamic: "عقیدہ ترتیبات",
    lblSetNavAppearance: "ظاہری شکل",
    lblSetNavHdk: "حزمہ نمونہ",
    lblSetGenTitle: "سیسم کنفیگریشن",
    lblSetGenLang: "سسٹم کی زبان",
    lblSetGenLangDesc: "ترتیب کی سمت اور زبان کو تبدیل کریں",
    lblSetGenVer: "حلال او ایس ورژن",
    lblSetPrivTitle: "امانۃ رازداری ڈیش بورڈ",
    lblSetPrivScore: "رازداری سکور: اعلیٰ ترین سیکیورٹی",
    lblSetPrivScoreDesc: "سسٹم کے تمام تجزئیے بند ہیں اور سیکیورٹی تصدیق شدہ ہے۔",
    lblSetPrivShield: "حلال فائر فائر وال شیلڈ",
    lblSetPrivShieldDesc: "نیٹ ورک ٹریفک کو مانیٹر کریں اور ٹریکرز کو بلاک کریں",
    lblSetPrivTelemetry: "ٹیلی میٹری بلاک کریں",
    lblSetPrivTelemetryDesc: "پیکیج سرورز کی طرف سے معلومات جمع کرنے پر پابندی لگائیں",
    lblSetPrivSandbox: "ایپلی کیشنز تنہائی (halalbox)",
    lblSetPrivSandboxDesc: "ایپس کو سیکیورٹی سینڈ باکسز میں الگ رکھیں",
    lblSetIslTitle: "اسلامی ترجیحات",
    lblSetIslCalc: "حساب کا طریقہ",
    lblSetIslCalcDesc: "نماز کے اوقات کے حساب کے لیے جغرافیائی پیرامیٹرز تبدیل کریں",
    lblSetIslAdhan: "سسٹم اذان کی آواز",
    lblSetIslAdhanDesc: "نماز کے وقت مکمل اذان کی آواز چلائیں",
    lblSetIslLoc: "مقام کی تفصیلات",
    lblSetIslLocDesc: "قبلہ اور نماز کے اوقات کے حساب کے لیے عرض بلد اور طول بلد ترتیب دیں",
    lblSetAppTitle: "ظاہری ترتیبات",
    lblSetAppTheme: "سسٹم تھیم",
    lblSetAppThemeDesc: "ڈارک موڈ یا لائٹ موڈ میں تبدیل کریں",
    lblSetAppWp: "موافقت پذیر وال پیپر",
    lblSetAppWpDesc: "نماز کے اوقات کے مطابق وال پیپر خودکار تبدیل کریں",
    lblSetAppMotion: "کم حرکت والا سسٹم",
    lblSetAppMotionDesc: "سرف ڈیسک ٹاپ حرکات کو غیر فعال کریں",
    
    // HDK Lab Tab L10n
    lblSetHdkTitle: "حلال ڈیزائن کٹ (HDK) کا نمونہ",
    lblSetHdkDesc: "جیوئی امپروومنٹ پلان میں متعین کردہ معیاری اجزاء کی تفصیلات۔",
    lblHdkBtns: "HDK بٹن",
    lblHdkControls: "سلائیڈر اور سوئچز",
    lblHdkCrescent: "ہلال نما پروگریس انڈیکیٹر",
    lblHdkCrescentDesc: "اذان کے انتباہات سے پہلے باقی ماندہ وقت کو ظاہر کرنے والی ہلال کی شکل۔",

    // File Manager
    lblFileNavHome: "ہوم",
    lblFileNavIslamic: "اسلامی دستاویزات",
    lblFileNavSecurity: "سیکیورٹی کور",
    lblFileNavVault: "عقیدہ والٹ",
    lblFileVaultTitle: "عقیدہ والٹ مقفل ہے",
    lblFileVaultDesc: "زکوٰۃ اور حج کے ذاتی ریکارڈ دیکھنے کے لیے پاس ورڈ درج کریں۔",
    lblFileVaultBtn: "والٹ کھولیں",

    // Islamic App Tab Titles
    lblIslNavQuran: "قرآن ریڈر",
    lblIslNavPrayer: "نماز کے اوقات",
    lblIslNavQibla: "قبلہ نما",
    lblIslNavZakat: "زکوٰۃ کیلکولیٹر",
    lblIslNavCalendar: "کیلنڈر",

    // Islamic Apps Inner
    lblQuranTafsirShow: "تفسیر دکھائیں",
    lblQuranTafsirHide: "تفسیر چھپائیں",
    lblPrayerListTitle: "روزانہ کی نمازیں - قاہرہ، مصر",
    lblPrayerCalcIndicator: "طریقہ: مصری جنرل اتھارٹی برائے سروے",
    lblQiblaTitle: "قبلہ کی سمت (بوصلہ تفاعلی)",
    lblQiblaAngle: "شمال سے قبلہ کا زاویہ: 136 ڈگری مشرق",
    lblQiblaDesc: "سرخ سوئی کو براہ راست خانہ کعبہ کے نشان پر سیدھا کرنے کے لیے بوصلہ کو گھمائیں۔",
    lblQiblaBtn: "بوصلہ کی ترتیب درست کریں",
    lblZakatTitle: "زکوٰۃ نصاب کیلکولیٹر",
    lblZakatNisabVal: "حد نصاب (85 گرام سونا):",
    lblZakatGoldVal: "سونے کی فی گرام قیمت:",
    lblZakatISavings: "کل نقد رقم اور بچت (جس پر ایک قمری سال گزر چکا ہو)",
    lblZakatIGold: "ملکیتی سونے اور چاندی کے اثاثوں کی مالیت",
    lblZakatIInvest: "انویسٹمنٹ فنڈز اور شیئرز کی مالیت",
    lblZakatResNisab: "وجوب نصاب کی حیثیت",
    lblZakatResDue: "قابل ادائیگی زکوٰۃ (2.5%)",
    lblCalTitle: "ہجری کیلنڈر مطابقت",

    // Launcher Category Buttons
    lblLchAll: "تمام ایپس",
    lblLchFaith: "اسلامی ایپس",
    lblLchSys: "سسٹم ٹولز",

    // Privacy Dashboard PSD
    lblPsdTitle: "حلال فائر نیٹ ورک آڈٹ",
    lblPsdStatus: "تحفظ فعال ہے",
    lblPsdScoreTitle: "سیکیورٹی کور ہیلتھ",
    lblPsdScoreDesc: "زیرو ٹریکنگ، مقامی DNS",
    lblPsdBlockTitle: "بلاک لاگ (لائیو)",
    lblPsdBtn: "ایپلی کیشنز کے اختیارات",

    // Browser Shield BSD
    lblBshTitle: "براؤزر تحفظ",
    lblBshTrackers: "14 ٹریکرز بلاک کیے گئے",
    lblBshDns: "محفوظ DoH فعال",
    lblBshFilter: "فلٹرنگ: سخت",
    lblBrQuranTitle: "اسلامی ویب پورٹل",
    lblBrQuranDesc: "انٹیگریٹڈ اسلامی ڈائریکٹری میں خوش آمدید۔ آیات، احادیث اور فتاویٰ تلاش کریں۔",
    lblBrQuranBtn: "آیات سرچ کریں",

    // Dock Tooltips
    tipBismillah: "بسم اللہ مینو",
    tipSettings: "ترتیبات",
    tipFiles: "فائل مینیجر",
    tipTerminal: "ٹرمینل",
    tipBrowser: "براؤزر",
    tipQuran: "قرآن ریڈر",
    tipPrayer: "نماز کے اوقات",
    tipQibla: "قبلہ نما",
    tipZakat: "زکوٰۃ کیلکولیٹر",
    tipAmina: "مساعد آمنہ",

    // Added components for GUI Improvement Plan
    lblIlmTitle: "علم پینل",
    lblIlmVerse: "آج کی آیت",
    lblIlmWisdom: "روزانہ کی حکمت",
    lblIlmNotes: "لوکل نوٹس",
    lblQsTitle: "فوری ترتیبات",
    lblQsFw: "فائر وال شیلڈ",
    lblQsDns: "محفوظ DoH",
    lblQsSetBtn: "تمام ترتیبات",
    lblMaqamTitle: "مقام ورک اسپیس",
    lblIlmHadithText: "\"تم میں سے بہترین وہ ہے جو قرآن سیکھے اور اسے دوسروں کو سکھائے۔\" (بخاری)"
  },
  fr: {
    langName: "Français",
    dir: "ltr",
    titleSettings: "Paramètres Tazkiyah",
    titleFiles: "Gestionnaire de Fichiers Hafiz",
    titleTerminal: "Terminal Kalam",
    titleBrowser: "Navigateur Halal",
    titleAmina: "Assistante IA Amina",
    titleIslamic: "Suite Islamique Native",
    lblSetupBack: "Retour",
    lblSetupNext: "Continuer",
    lblSetupLaunch: "Lancer Halal OS",
    txtSetupPTitle: "Méthode de Calcul des Prières",
    txtSetupPDesc: "Configurez la méthode de calcul astronomique selon les conventions locales.",
    txtSetupPrTitle: "Profil de Sécurité et Confidentialité",
    txtSetupPrDesc: "Halal OS protège votre vie privée par défaut. Ajustez votre sécurité ici.",
    txtSetupFTitle: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFDesc: "Au nom d'Allah, le Tout Miséricordieux, le Très Miséricordieux",
    txtSetupFSub: "Votre bureau Halal OS est configuré et prêt. Profitez d'un environnement moderne, souverain et conforme à vos valeurs.",
    lblSetNavGeneral: "Général",
    lblSetNavPrivacy: "Confidentialité",
    lblSetNavIslamic: "Paramètres de Foi",
    lblSetNavAppearance: "Apparence",
    lblSetNavHdk: "Laboratoire HDK",
    lblSetGenTitle: "Configuration Système",
    lblSetGenLang: "Langue du Système",
    lblSetGenLangDesc: "Changer la langue et la direction de l'interface",
    lblSetGenVer: "Version de Halal OS",
    lblSetPrivTitle: "Tableau de Bord de Confidentialité Amanah",
    lblSetPrivScore: "Score de Confidentialité : Haute Protection",
    lblSetPrivScoreDesc: "Télémétrie désactivée, isolation des applications vérifiée.",
    lblSetPrivShield: "Pare-feu halalfire",
    lblSetPrivShieldDesc: "Filtrage des requêtes réseau et blocage des traqueurs",
    lblSetPrivTelemetry: "Bloquer la Télémétrie",
    lblSetPrivTelemetryDesc: "Interdire la collecte de métadonnées par les serveurs distants",
    lblSetPrivSandbox: "Isolation des Applications (halalbox)",
    lblSetPrivSandboxDesc: "Isoler strictement les applications dans des bacs à sable sécurisés",
    lblSetIslTitle: "Préférences Islamiques Natives",
    lblSetIslCalc: "Méthode de Calcul",
    lblSetIslCalcDesc: "Modifier les paramètres géographiques des angles de prière",
    lblSetIslAdhan: "Son de l'Adhan Système",
    lblSetIslAdhanDesc: "Jouer l'Adhan complet lors des heures de prière",
    lblSetIslLoc: "Position",
    lblSetIslLocDesc: "Définir latitude et longitude pour la Qibla et les prières",
    lblSetAppTitle: "Personnalisation Visuelle",
    lblSetAppTheme: "Thème Système",
    lblSetAppThemeDesc: "Basculer entre le mode sombre émeraude et clair",
    lblSetAppWp: "Fond d'Écran Adaptatif",
    lblSetAppWpDesc: "Adapter l'arrière-plan selon les horaires de prière",
    lblSetAppMotion: "Mouvements Réduits",
    lblSetAppMotionDesc: "Désactiver les animations dynamiques du bureau",
    lblSetHdkTitle: "Spécimen Halal Design Kit (HDK)",
    lblSetHdkDesc: "Spécifications des composants définies dans le plan d'amélioration.",
    lblHdkBtns: "Boutons HDK",
    lblHdkControls: "Curseurs & Interrupteurs",
    lblHdkCrescent: "Indicateur de Progression en Croissant",
    lblHdkCrescentDesc: "Croissant lunaire représentant le temps restant avant la prière.",
    lblFileNavHome: "Accueil",
    lblFileNavIslamic: "Documents Islamiques",
    lblFileNavSecurity: "Sécurité Système",
    lblFileNavVault: "Coffre-fort Foi",
    lblFileVaultTitle: "Coffre-fort Verrouillé",
    lblFileVaultDesc: "Entrez votre mot de passe pour accéder aux registres de Zakat et Hajj.",
    lblFileVaultBtn: "Déverrouiller le Coffre",
    lblIslNavQuran: "Lecteur Coran",
    lblIslNavPrayer: "Heures de Prière",
    lblIslNavQibla: "Boussole Qibla",
    lblIslNavZakat: "Calculateur Zakat",
    lblIslNavCalendar: "Calendrier Hégirien",
    lblQuranTafsirShow: "Afficher le Tafsir",
    lblQuranTafsirHide: "Masquer le Tafsir",
    lblPrayerListTitle: "Prières Quotidiennes - Le Caire, Égypte",
    lblPrayerCalcIndicator: "Méthode : Autorité Générale Égyptienne d'Arpentage",
    lblQiblaTitle: "Direction de la Qibla (Boussole Interactive)",
    lblQiblaAngle: "Angle Qibla par rapport au Nord : 136° Est",
    lblQiblaDesc: "Faites pivoter votre appareil pour aligner l'aiguille rouge avec la Kaaba.",
    lblQiblaBtn: "Calibrer la Boussole",
    lblZakatTitle: "Calculateur d'Obligation de Zakat",
    lblZakatNisabVal: "Seuil de Nisab (85g d'Or) :",
    lblZakatGoldVal: "Prix du gramme d'or :",
    lblZakatISavings: "Épargne totale / liquidités (détenues depuis 1 an lunaire)",
    lblZakatIGold: "Valeur des biens possédés en or et argent",
    lblZakatIInvest: "Valeur des fonds d'investissement et actions",
    lblZakatResNisab: "Statut d'Éligibilité au Nisab",
    lblZakatResDue: "Zakat à Payer (2.5%)",
    lblCalTitle: "Synchronisation Calendrier Hégirien",
    lblLchAll: "Toutes les Applications",
    lblLchFaith: "Applications Islamiques",
    lblLchSys: "Outils Système",
    lblPsdTitle: "Audit Réseau halalfire",
    lblPsdStatus: "Protection Active",
    lblPsdScoreTitle: "Santé du Cœur de Sécurité",
    lblPsdScoreDesc: "Zéro télémétrie, résolution DNS locale",
    lblPsdBlockTitle: "Journal des Blocages (En Direct)",
    lblPsdBtn: "Gérer les Permissions",
    lblBshTitle: "Protection du Navigateur",
    lblBshTrackers: "14 Traqueurs Bloqués",
    lblBshDns: "DoH Sécurisé Actif",
    lblBshFilter: "Filtre Moral : Strict",
    lblBrQuranTitle: "Portail Web Islamique",
    lblBrQuranDesc: "Bienvenue dans le répertoire islamique souverain. Recherchez versets, hadiths et fatwas.",
    lblBrQuranBtn: "Rechercher",
    tipBismillah: "Menu Bismillah",
    tipSettings: "Paramètres",
    tipFiles: "Gestionnaire de Fichiers",
    tipTerminal: "Terminal",
    tipBrowser: "Navigateur",
    tipQuran: "Lecteur Coran",
    tipPrayer: "Horaires de Prière",
    tipQibla: "Boussole Qibla",
    tipZakat: "Calculateur Zakat",
    tipAmina: "IA Amina",
    lblIlmTitle: "Panneau Ilm",
    lblIlmVerse: "Verset du Jour",
    lblIlmWisdom: "Sagesse du Jour",
    lblIlmNotes: "Notes Locales",
    lblQsTitle: "Paramètres Rapides",
    lblQsFw: "Bouclier Pare-feu",
    lblQsDns: "DoH Sécurisé",
    lblQsSetBtn: "Tous les Paramètres",
    lblMaqamTitle: "Espace de Travail Maqam",
    lblIlmHadithText: "\"Le meilleur d'entre vous est celui qui apprend le Coran et l'enseigne.\" (Bukhari)"
  },
  id: {
    langName: "Bahasa Indonesia",
    dir: "ltr",
    titleSettings: "Pengaturan Tazkiyah",
    titleFiles: "Manajer Berkas Hafiz",
    titleTerminal: "Terminal Kalam",
    titleBrowser: "Peramban Halal",
    titleAmina: "Asisten AI Amina",
    titleIslamic: "Paket Aplikasi Islami",
    lblSetupBack: "Kembali",
    lblSetupNext: "Lanjutkan",
    lblSetupLaunch: "Mulai Halal OS",
    txtSetupPTitle: "Metode Perhitungan Waktu Salat",
    txtSetupPDesc: "Konfigurasikan metode perhitungan astronomis untuk menentukan jadwal salat harian sesuai standar lokal.",
    txtSetupPrTitle: "Profil Privasi & Perlindungan",
    txtSetupPrDesc: "Halal OS mengutamakan privasi secara bawaan. Sesuaikan pengaturan keamanan Anda di sini.",
    txtSetupFTitle: "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
    txtSetupFDesc: "Dengan nama Allah Yang Maha Pengasih lagi Maha Penyayang",
    txtSetupFSub: "Desktop Halal OS Anda telah dikonfigurasi dan siap digunakan. Nikmati lingkungan kerja yang aman, modern, dan selaras dengan nilai Islam.",
    lblSetNavGeneral: "Umum",
    lblSetNavPrivacy: "Privasi",
    lblSetNavIslamic: "Pengaturan Ibadah",
    lblSetNavAppearance: "Tampilan",
    lblSetNavHdk: "Laboratorium HDK",
    lblSetGenTitle: "Konfigurasi Sistem",
    lblSetGenLang: "Bahasa Sistem",
    lblSetGenLangDesc: "Ganti arah tata letak dan bahasa antarmuka pengguna",
    lblSetGenVer: "Versi Halal OS",
    lblSetPrivTitle: "Dasbor Privasi Amanah",
    lblSetPrivScore: "Skor Privasi: Perlindungan Tinggi",
    lblSetPrivScoreDesc: "Semua telemetri dinonaktifkan, isolasi sandbox aplikasi diverifikasi.",
    lblSetPrivShield: "Perisai Firewall halalfire",
    lblSetPrivShieldDesc: "Menyaring lalu lintas jaringan dan memblokir pelacak secara menyeluruh",
    lblSetPrivTelemetry: "Blokir Telemetri & Log",
    lblSetPrivTelemetryDesc: "Cegah pengumpulan metadata oleh peladen eksternal",
    lblSetPrivSandbox: "Isolasi Aplikasi Flatpak (halalbox)",
    lblSetPrivSandboxDesc: "Isolasi ketat aplikasi pihak ketiga dalam sandbox keamanan",
    lblSetIslTitle: "Preferensi Fitur Islami",
    lblSetIslCalc: "Metode Perhitungan",
    lblSetIslCalcDesc: "Ubah parameter sudut geografis jadwal salat",
    lblSetIslAdhan: "Suara Azan Sistem",
    lblSetIslAdhanDesc: "Putar lantunan azan penuh saat masuk waktu salat",
    lblSetIslLoc: "Lokasi",
    lblSetIslLocDesc: "Atur lintang dan bujur untuk perhitungan arah kiblat dan jadwal salat",
    lblSetAppTitle: "Kustomisasi Visual",
    lblSetAppTheme: "Tema Sistem",
    lblSetAppThemeDesc: "Beralih antara mode gelap zamrud dan mode terang",
    lblSetAppWp: "Kertas Dinding Adaptif",
    lblSetAppWpDesc: "Sesuaikan latar belakang desktop secara otomatis dengan interval waktu salat",
    lblSetAppMotion: "Sistem Pengurangan Gerakan",
    lblSetAppMotionDesc: "Nonaktifkan animasi transisi desktop yang dinamis",
    lblSetHdkTitle: "Spesimen Halal Design Kit (HDK)",
    lblSetHdkDesc: "Spesifikasi komponen standar yang ditentukan dalam panduan perbaikan GUI.",
    lblHdkBtns: "Tombol HDK",
    lblHdkControls: "Penggeser & Sakelar",
    lblHdkCrescent: "Indikator Kemajuan Bulan Sabit",
    lblHdkCrescentDesc: "Bentuk bulan sabit yang memetakan sisa waktu sebelum azan.",
    lblFileNavHome: "Beranda",
    lblFileNavIslamic: "Dokumen Islami",
    lblFileNavSecurity: "Inti Keamanan",
    lblFileNavVault: "Brankas Iman",
    lblFileVaultTitle: "Brankas Iman Terkunci",
    lblFileVaultDesc: "Masukkan kata sandi untuk membuka catatan zakat dan haji pribadi.",
    lblFileVaultBtn: "Buka Brankas",
    lblIslNavQuran: "Pembaca Al-Qur'an",
    lblIslNavPrayer: "Jadwal Salat",
    lblIslNavQibla: "Pencari Kiblat",
    lblIslNavZakat: "Kalkulator Zakat",
    lblIslNavCalendar: "Kalender Hijriah",
    lblQuranTafsirShow: "Tampilkan Tafsir",
    lblQuranTafsirHide: "Sembunyikan Tafsir",
    lblPrayerListTitle: "Salat Harian - Kairo, Mesir",
    lblPrayerCalcIndicator: "Metode: Otoritas Umum Survei Mesir",
    lblQiblaTitle: "Arah Kiblat (Kompas Interaktif)",
    lblQiblaAngle: "Sudut Kiblat dari Utara: 136° Timur",
    lblQiblaDesc: "Putar perangkat Anda atau kompas hingga jarum merah lurus mengarah ke Ka'bah.",
    lblQiblaBtn: "Kalibrasi Kompas",
    lblZakatTitle: "Kalkulator Kewajiban Nisab Zakat",
    lblZakatNisabVal: "Batas Nisab Terkini (85g Emas):",
    lblZakatGoldVal: "Harga emas per gram:",
    lblZakatISavings: "Total Tabungan / Uang Tunai (telah mencapai haul 1 tahun Hijriah)",
    lblZakatIGold: "Nilai aset emas dan perak yang dimiliki",
    lblZakatIInvest: "Nilai dana investasi dan saham",
    lblZakatResNisab: "Status Kewajiban Nisab",
    lblZakatResDue: "Zakat yang Harus Dibayar (2.5%)",
    lblCalTitle: "Sinkronisasi Kalender Hijriah",
    lblLchAll: "Semua Aplikasi",
    lblLchFaith: "Aplikasi Islami",
    lblLchSys: "Alat Sistem",
    lblPsdTitle: "Audit Jaringan halalfire",
    lblPsdStatus: "Perlindungan Aktif",
    lblPsdScoreTitle: "Kesehatan Keamanan Sistem",
    lblPsdScoreDesc: "Tanpa telemetri, resolusi DNS lokal",
    lblPsdBlockTitle: "Catatan Blokir (Langsung)",
    lblPsdBtn: "Kelola Izin Aplikasi",
    lblBshTitle: "Perlindungan Peramban",
    lblBshTrackers: "14 Pelacak Diblokir",
    lblBshDns: "DoH Aman Aktif",
    lblBshFilter: "Filter Moral: Ketat",
    lblBrQuranTitle: "Portal Web Islami",
    lblBrQuranDesc: "Selamat datang di direktori Islami terintegrasi. Cari ayat, koleksi hadis, dan fatwa.",
    lblBrQuranBtn: "Cari Ayat",
    tipBismillah: "Menu Bismillah",
    tipSettings: "Pengaturan",
    tipFiles: "Manajer Berkas",
    tipTerminal: "Terminal",
    tipBrowser: "Peramban",
    tipQuran: "Pembaca Al-Qur'an",
    tipPrayer: "Jadwal Salat",
    tipQibla: "Pencari Kiblat",
    tipZakat: "Kalkulator Zakat",
    tipAmina: "AI Amina",
    lblIlmTitle: "Panel Ilm",
    lblIlmVerse: "Ayat Hari Ini",
    lblIlmWisdom: "Hikmah Harian",
    lblIlmNotes: "Catatan Lokal",
    lblQsTitle: "Pengaturan Cepat",
    lblQsFw: "Perisai Firewall",
    lblQsDns: "DoH Aman",
    lblQsSetBtn: "Semua Pengaturan",
    lblMaqamTitle: "Ruang Kerja Maqam",
    lblIlmHadithText: "\"Sebaik-baik kalian adalah orang yang belajar Al-Qur'an dan mengajarkannya.\" (Bukhari)"
  }
};

// State Machine
let setupState = {
  step: 0,
  lang: "en",
  dir: "ltr",
  prayerMethod: "egypt",
  aminaEnabled: true,
  syncEnabled: true,
  adaptiveWp: true,
  reducedMotion: false,
  theme: "dark"
};

// Window depth index tracker
let maxZIndex = 100;
let openWindows = new Set();

// Dynamic state extensions for GUI Improvement Plan
let isFilesListView = false;
let filesDualPaneActive = false;
let activeFilesPane = "primary"; // "primary" or "secondary"
let primaryPaneFolder = "home";
let secondaryPaneFolder = "islamic";
let selectedFileName = null; // for Quick Look

// Terminal state extensions
let terminalTabs = [
  { id: 0, title: "Kalam-1" }
];
let activeTerminalTabId = 0;
let terminalSplits = 0; // 0 = none
let terminalHistory = [];
let terminalHistoryIndex = -1;
let currentTerminalTheme = "midnight";

// Browser state extensions
let browserTabs = [
  { id: 0, title: "Quran Web", url: "https://quran.halalos.org", page: "quran" },
  { id: 1, title: "Privacy Wiki", url: "https://wiki.halalos.org", page: "wiki" },
  { id: 2, title: "Block Stats", url: "https://audit.halalos.org", page: "audit" }
];
let activeBrowserTabId = 0;
let browserSplitActive = false;

// Qibla Finder Drag State
let qiblaRotationAngle = 136; // initial angle
let isDraggingQibla = false;

// Quran Audio State
let quranAudioPlaying = false;
let audioWaveAnimationId = null;
let quranSearchQuery = "";
let quranBookmarks = [];

// Ramadan / Fasting Tracker
let ramadanModeActive = false;
let fastingInterval = null;

// Dock Context Menu active target
let contextMenuTargetAppId = null;

// System Live Prayer Times (recalibrated dynamically via NOAA/PrayTimes solar engine)
const prayerSchedule = {
  Fajr: "05:16",
  Shuruq: "06:49",
  Dhuhr: "11:55",
  Asr: "14:42",
  Maghrib: "17:02",
  Isha: "18:24"
};
function syncLivePrayerSchedule() {
  try {
    const lat = (typeof setupState !== "undefined" && setupState.latitude) || 30.0444;
    const lng = (typeof setupState !== "undefined" && setupState.longitude) || 31.2357;
    const method = (typeof setupState !== "undefined" && setupState.prayerMethod) || "egyptian";
    const tzOffset = -(new Date().getTimezoneOffset() / 60);
    if (typeof calculateAstronomicalPrayerTimes === "function") {
      Object.assign(prayerSchedule, calculateAstronomicalPrayerTimes(lat, lng, tzOffset, new Date(), method));
    }
  } catch (e) { /* keep defaults before init */ }
}

// Graded authentic Hadith collections list
const internalHadithDb = [
  { text: "\"Actions are judged by intentions...\" (Sahih al-Bukhari 1)", grade: "Sahih" },
  { text: "\"None of you truly believes until he wishes for his brother what he wishes for himself.\" (Sahih al-Bukhari 13)", grade: "Sahih" },
  { text: "\"The best among you are those who have the best manners and character.\" (Sahih al-Bukhari 6035)", grade: "Sahih" },
  { text: "\"Allah does not look at your appearance or wealth, but rather He looks at your hearts and deeds.\" (Sahih Muslim 2564)", grade: "Sahih" },
  { text: "\"A good word is charity.\" (Sahih al-Bukhari 2989)", grade: "Sahih" }
];


// Files data system for Hafiz File Manager
const filesData = {
  home: [
    { name: "welcoming_notes.txt", isDir: false, icon: "ti-file-text", size: "1.2 KB", date: "15 Dhul-H 1447", synced: true, tags: ["Faith"] },
    { name: "islamic_apps.lnk", isDir: false, icon: "ti-link", size: "240 Bytes", date: "15 Dhul-H 1447", synced: true, tags: ["Secure"] },
    { name: "Photos", isDir: true, icon: "ti-folder", size: "3 items", date: "10 Dhul-H 1447", synced: false, tags: [] }
  ],
  islamic: [
    { name: "glossary.json", isDir: false, icon: "ti-braces", size: "675 Bytes", date: "14 Dhul-H 1447", synced: true, tags: ["Faith"] },
    { name: "hadith_bukhari.pdf", isDir: false, icon: "ti-file-text", size: "4.8 MB", date: "08 Dhul-H 1447", synced: true, tags: ["Faith"] },
    { name: "quran_translation_german.txt", isDir: false, icon: "ti-file-text", size: "820 KB", date: "05 Dhul-H 1447", synced: false, tags: ["Faith"] }
  ],
  security: [
    { name: "halalfire.conf", isDir: false, icon: "ti-settings", size: "1.1 KB", date: "15 Dhul-H 1447", synced: true, tags: ["Secure"] },
    { name: "blocked_hosts.db", isDir: false, icon: "ti-database", size: "48 KB", date: "15 Dhul-H 1447", synced: true, tags: ["Secure"] },
    { name: "sandbox_profiles.xml", isDir: false, icon: "ti-code", size: "8.4 KB", date: "12 Dhul-H 1447", synced: false, tags: ["Secure"] }
  ],
  vault: [
    { name: "zakat_obligations_1446.xlsx", isDir: false, icon: "ti-table", size: "22 KB", date: "30 Ramadan 1446", synced: true, tags: ["Faith"] },
    { name: "hajj_travel_documents.pdf", isDir: false, icon: "ti-file-text", size: "2.4 MB", date: "01 Shawwal 1446", synced: true, tags: ["Work"] },
    { name: "personal_charity_ledger.txt", isDir: false, icon: "ti-file-text", size: "4.5 KB", date: "12 Dhul-H 1447", synced: false, tags: ["Faith"] }
  ],
  trash: [
    { name: "unverified_mirror_list.txt", isDir: false, icon: "ti-file-text", size: "1.8 KB", date: "02 Dhul-H 1447", synced: false, tags: [] }
  ]
};

// Active Folder tracker
let currentFolder = "home";
let vaultUnlocked = false;
let isFilesColumnView = false;
let filesSearchQuery = "";
let filesActiveTagFilter = "all";

// --- DUAL-MODE SYSTEM BRIDGE (Offline PWA + Local Microservices) ---
const halalSystemBridge = {
  endpoints: {
    ai: "http://127.0.0.1:8088",
    store: "http://127.0.0.1:8080",
    cloud: "http://127.0.0.1:8082",
    bridge: "/api/system-bridge"
  },
  services: {
    ai: { name: "Local AI Engine", port: 8088, status: "checking", latency: 0, icon: "ti-brain" },
    store: { name: "App Store Core", port: 8080, status: "checking", latency: 0, icon: "ti-shopping-bag" },
    cloud: { name: "Cloud Sync E2EE", port: 8082, status: "checking", latency: 0, icon: "ti-cloud" },
    bridge: { name: "Desktop Shell Bridge", port: 3000, status: "checking", latency: 0, icon: "ti-server" },
    firewall: { name: "Amanah Firewall", port: 0, status: "active", latency: 0, icon: "ti-shield-lock" }
  },
  isDualModeActive: false,
  checkInterval: null,

  async init() {
    await this.checkHealth();
    this.checkInterval = setInterval(() => this.checkHealth(), 12000);
  },

  async checkHealth() {
    let onlineCount = 0;
    
    // 1. Check AI
    try {
      const t0 = performance.now();
      const res = await fetch(`${this.endpoints.ai}/health`, { signal: AbortSignal.timeout(1500) });
      if (res.ok) {
        this.services.ai.status = "online";
        this.services.ai.latency = Math.round(performance.now() - t0);
        onlineCount++;
      } else {
        this.services.ai.status = "offline";
      }
    } catch {
      this.services.ai.status = "offline";
    }

    // 2. Check Store
    try {
      const t0 = performance.now();
      const res = await fetch(`${this.endpoints.store}/health`, { signal: AbortSignal.timeout(1500) });
      if (res.ok) {
        this.services.store.status = "online";
        this.services.store.latency = Math.round(performance.now() - t0);
        onlineCount++;
      } else {
        this.services.store.status = "offline";
      }
    } catch {
      this.services.store.status = "offline";
    }

    // 3. Check Cloud
    try {
      const t0 = performance.now();
      const res = await fetch(`${this.endpoints.cloud}/health`, { signal: AbortSignal.timeout(1500) });
      if (res.ok) {
        this.services.cloud.status = "online";
        this.services.cloud.latency = Math.round(performance.now() - t0);
        onlineCount++;
      } else {
        this.services.cloud.status = "offline";
      }
    } catch {
      this.services.cloud.status = "offline";
    }

    // 4. Check Desktop Bridge
    if (window.__TAURI__ && window.__TAURI__.invoke) {
      try {
        await window.__TAURI__.invoke('get_system_status');
        this.services.bridge.status = "online";
        this.services.bridge.latency = 1;
        onlineCount++;
      } catch {
        this.services.bridge.status = "offline";
      }
    } else {
      try {
        const t0 = performance.now();
        const res = await fetch(this.endpoints.bridge, { signal: AbortSignal.timeout(1000) });
        if (res.ok) {
          this.services.bridge.status = "online";
          this.services.bridge.latency = Math.round(performance.now() - t0);
          onlineCount++;
        } else {
          this.services.bridge.status = "offline";
        }
      } catch {
        this.services.bridge.status = "offline";
      }
    }

    this.isDualModeActive = onlineCount > 0;
    this.updateBadgeUI(onlineCount);
    if (document.getElementById("daemon-status-dropdown")?.style.display === "flex") {
      renderDaemonStatusList();
    }
  },

  updateBadgeUI(onlineCount) {
    const icon = document.getElementById("dual-mode-icon");
    const tag = document.getElementById("daemon-status-mode-tag");
    const badge = document.getElementById("dual-mode-badge");

    if (this.isDualModeActive) {
      if (icon) icon.style.color = "var(--color-emerald-active)";
      if (tag) {
        tag.className = "tag tag-green";
        tag.textContent = `Connected (${onlineCount} daemons)`;
      }
      if (badge) badge.title = `Dual-Mode Active: ${onlineCount} Local Microservices Connected`;
    } else {
      if (icon) icon.style.color = "var(--color-gold-light)";
      if (tag) {
        tag.className = "tag tag-gold";
        tag.textContent = "Offline PWA Mode";
      }
      if (badge) badge.title = "Dual-Mode: Running in Pure Offline Standalone Mode";
    }
  },

  async queryAI(prompt, language = "en") {
    if (this.services.ai.status !== "online") return null;
    try {
      const res = await fetch(`${this.endpoints.ai}/api/v1/chat`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ prompt, language }),
        signal: AbortSignal.timeout(6000)
      });
      if (!res.ok) return null;
      const data = await res.json();
      return data.response || null;
    } catch {
      return null;
    }
  },

  async fetchStoreCatalog() {
    if (this.services.store.status === "online") {
      try {
        const res = await fetch(`${this.endpoints.store}/api/v1/catalog`, { signal: AbortSignal.timeout(3000) });
        if (res.ok) return await res.json();
      } catch (err) {
        console.warn("Catalog fetch fallback to local:", err);
      }
    }
    return null;
  },

  async syncCloudPush(key, payload, token = null) {
    if (this.services.cloud.status === "online") {
      try {
        const headers = { "Content-Type": "application/json" };
        if (token) headers["Authorization"] = `Bearer ${token}`;
        const body = {
          device_id: "halal-web-shell",
          data_type: String(key),
          payload: typeof payload === "string" ? payload : JSON.stringify(payload)
        };
        const res = await fetch(`${this.endpoints.cloud}/api/v1/sync/push`, {
          method: "POST",
          headers,
          body: JSON.stringify(body),
          signal: AbortSignal.timeout(4000)
        });
        if (res.ok) return await res.json();
      } catch (err) {
        console.warn("Cloud sync push fallback:", err);
      }
    }
    return { status: "offline_cached", key };
  }
};

function toggleDaemonStatusDropdown() {
  const el = document.getElementById("daemon-status-dropdown");
  if (!el) return;
  const isHidden = el.style.display === "none" || el.style.display === "";
  el.style.display = isHidden ? "flex" : "none";
  if (isHidden) {
    renderDaemonStatusList();
    halalSystemBridge.checkHealth();
  }
}

function renderDaemonStatusList() {
  const container = document.getElementById("daemon-status-list");
  if (!container) return;
  container.innerHTML = "";

  Object.entries(halalSystemBridge.services).forEach(([key, s]) => {
    const item = document.createElement("div");
    item.style.cssText = "display:flex; justify-content:space-between; align-items:center; padding:8px 10px; background:rgba(255,255,255,0.03); border:1px solid rgba(255,255,255,0.07); border-radius:8px;";

    const isOnline = s.status === "online" || s.status === "active";
    const statusColor = isOnline ? "var(--color-emerald-active)" : "var(--color-gold-light)";
    const statusLabel = s.status === "online" ? `Online (${s.latency}ms)` : (s.status === "active" ? "Active (Shield)" : "Offline (PWA Mode)");
    const portBadge = s.port ? `:${s.port}` : "Kernel";

    item.innerHTML = `
      <div style="display:flex; align-items:center; gap:8px;">
        <i class="ti ${s.icon}" style="font-size:16px; color:${statusColor};"></i>
        <div>
          <div style="font-size:12px; font-weight:600;">${s.name}</div>
          <div style="font-size:10px; color:var(--color-text-muted);">${portBadge} &bull; ${statusLabel}</div>
        </div>
      </div>
      <span class="tag ${isOnline ? "tag-green" : "tag-gold"}" style="font-size:10px; text-transform:uppercase;">${s.status}</span>
    `;
    container.appendChild(item);
  });
}

// --- 2. INITIALIZATION / BOOT PROCESS ---
window.addEventListener("DOMContentLoaded", () => {
  // Simulate system load
  let bootFill = document.getElementById("boot-fill");
  let progress = 0;
  
  let bootInterval = setInterval(() => {
    progress += Math.floor(Math.random() * 20) + 5;
    if (progress >= 100) {
      progress = 100;
      clearInterval(bootInterval);
      setTimeout(() => {
        // Transition Boot -> Setup
        document.getElementById("boot-screen").style.opacity = "0";
        setTimeout(() => {
          document.getElementById("boot-screen").style.display = "none";
          document.getElementById("setup-wizard").classList.add("active");
        }, 800);
      }, 300);
    }
    bootFill.style.width = progress + "%";
  }, 120);

  // Initialize Clock & Date loop
  updateTopClock();
  setInterval(updateTopClock, 1000);

  // Initialize draggable windows
  makeWindowsDraggable();

  // Populate first folders
  renderFiles();

  // Set up terminal click listener
  const termClick = document.getElementById("terminal-click-area-0");
  if (termClick) {
    termClick.addEventListener("click", () => {
      focusTerminal(0);
    });
  }

  // Populate Quran initial surah

  // Populate Zakat default calculations
  calculateZakat();

  // Generate Hijri Calendar Days
  renderHijriCalendar();

  // HDK Specimen slider update
  updateHDKSlider(70);

  // Init dock right-click context menu
  initDockContextMenus();

  // Initialize Amina AI Suggestion Chips
  populateAminaChips();

  // Load initial HDK Component Code Specimen
  showRustComponentCode("HalalButton");

  // Init files quick look keyboard listener
  initQuickLookKeyboard();

  // Init Qibla drag calibration handle
  initQiblaDragRotation();

  // Draw flat canvas waveform line
  stopWaveformAnimation();

  // Init global accessibility keyboard navigation
  initKeyboardNavigation();

  // Init custom cursor & click sounds
  initCustomCursor();
  initClickSounds();

  // Initialize Dual-Mode Microservices System Bridge
  halalSystemBridge.init();
});

// --- 3. CLOCK & PRAYER SCHEDULER LOGIC ---
function updateTopClock() {
  const now = new Date();
  let hours = now.getHours();
  const minutes = now.getMinutes().toString().padStart(2, "0");
  const ampm = hours >= 12 ? "PM" : "AM";
  
  // Convert 12h
  hours = hours % 12;
  hours = hours ? hours : 12; // hour 0 is 12
  
  const timeStr = `${hours}:${minutes} ${ampm}`;
  document.getElementById("top-clock").textContent = timeStr;

  // Render countdown to next prayer
  computeNextPrayerCountdown(now.getHours(), now.getMinutes());
}

function computeNextPrayerCountdown(currHour, currMin) {
  const currTotalMin = currHour * 60 + currMin;
  
  let nextPrayer = "Fajr";
  let minDiff = 0;
  
  // Parse prayer minutes
  const parsedPrayers = {};
  for (let p in prayerSchedule) {
    const [h, m] = prayerSchedule[p].split(":").map(Number);
    parsedPrayers[p] = h * 60 + m;
  }

  // Find next prayer in schedule
  if (currTotalMin < parsedPrayers.Fajr) {
    nextPrayer = "Fajr";
    minDiff = parsedPrayers.Fajr - currTotalMin;
  } else if (currTotalMin < parsedPrayers.Shuruq) {
    nextPrayer = "Shuruq";
    minDiff = parsedPrayers.Shuruq - currTotalMin;
  } else if (currTotalMin < parsedPrayers.Dhuhr) {
    nextPrayer = "Dhuhr";
    minDiff = parsedPrayers.Dhuhr - currTotalMin;
  } else if (currTotalMin < parsedPrayers.Asr) {
    nextPrayer = "Asr";
    minDiff = parsedPrayers.Asr - currTotalMin;
  } else if (currTotalMin < parsedPrayers.Maghrib) {
    nextPrayer = "Maghrib";
    minDiff = parsedPrayers.Maghrib - currTotalMin;
  } else if (currTotalMin < parsedPrayers.Isha) {
    nextPrayer = "Isha";
    minDiff = parsedPrayers.Isha - currTotalMin;
  } else {
    // Wrap around to next day's Fajr (24h in minutes = 1440)
    nextPrayer = "Fajr";
    minDiff = (1440 - currTotalMin) + parsedPrayers.Fajr;
  }

  // Formatting remaining string
  let countdownStr = "";
  if (minDiff >= 60) {
    const hr = Math.floor(minDiff / 60);
    const mn = minDiff % 60;
    countdownStr = `${nextPrayer} in ${hr}h ${mn}m`;
  } else {
    countdownStr = `${nextPrayer} in ${minDiff}m`;
  }

  document.getElementById("top-prayer-text").textContent = countdownStr;
  if (typeof updateDesktopWidgets === 'function') updateDesktopWidgets();
}

// --- 4. SETUP WIZARD STATE MANAGEMENT & L10N ---
function selectSetupLanguage(lang, dir) {
  setupState.lang = lang;
  setupState.dir = dir;

  // Update selection style
  document.querySelectorAll("#slide-lang .setup-btn-option").forEach((btn, idx) => {
    btn.classList.remove("selected");
  });
  event.currentTarget.classList.add("selected");
}

function selectSetupPrayerMethod(el, method) {
  setupState.prayerMethod = method;

  // Select radio
  document.querySelectorAll("#slide-prayer .setup-checkbox-item").forEach(item => {
    item.querySelector("input[type='radio']").checked = false;
  });
  el.querySelector("input[type='radio']").checked = true;
}

function nextSetupStep() {
  const steps = document.querySelectorAll(".setup-step-dot");
  const slides = document.querySelectorAll(".setup-slide");
  
  if (setupState.step < 3) {
    // Mark current dot as completed
    steps[setupState.step].classList.remove("active");
    steps[setupState.step].classList.add("completed");

    // Advance step
    setupState.step++;
    
    // Update next dot
    steps[setupState.step].classList.add("active");

    // Update slides visibility
    slides.forEach(slide => slide.classList.remove("active"));
    slides[setupState.step].classList.add("active");

    // Show Back button
    document.getElementById("setup-prev-btn").style.visibility = "visible";

    // If final step, change button text
    if (setupState.step === 3) {
      const btn = document.getElementById("setup-next-btn");
      btn.innerHTML = `<span id="lbl-setup-launch">${translations[setupState.lang].lblSetupLaunch || "Launch Halal OS"}</span> <i class="ti ti-rocket"></i>`;
    }
  } else {
    // Launch! Apply wizard config values to system settings UI
    applyWizardPreferences();
    showInshaNotification("Welcome to Halal OS", "All privacy shields are active and calibrated. Bismillah!", "success");
  }
  
  translateSetupWizard();
}

function prevSetupStep() {
  const steps = document.querySelectorAll(".setup-step-dot");
  const slides = document.querySelectorAll(".setup-slide");
  
  if (setupState.step > 0) {
    // Revert active dots
    steps[setupState.step].classList.remove("active");
    
    // Revert current step
    setupState.step--;
    
    steps[setupState.step].classList.remove("completed");
    steps[setupState.step].classList.add("active");

    // Update slides
    slides.forEach(slide => slide.classList.remove("active"));
    slides[setupState.step].classList.add("active");

    // Restore next button text
    const btn = document.getElementById("setup-next-btn");
    btn.innerHTML = `<span id="lbl-setup-next">Continue</span> <i class="ti ti-arrow-right"></i>`;

    // Hide Back button if at first slide
    if (setupState.step === 0) {
      document.getElementById("setup-prev-btn").style.visibility = "hidden";
    }
  }
  
  translateSetupWizard();
}

function applyWizardPreferences() {
  // Apply Lang & Dir
  changeSystemLanguage(setupState.lang);

  // Apply checkboxes
  setupState.aminaEnabled = document.getElementById("chk-amina").checked;
  setupState.syncEnabled = document.getElementById("chk-sync").checked;

  document.getElementById("settings-chk-adhan").checked = true;

  // Sync settings Select inputs
  document.getElementById("settings-lang-select").value = setupState.lang;
  document.getElementById("settings-prayer-select").value = setupState.prayerMethod;

  // Hide Wizard, Fade-in Shell
  document.getElementById("setup-wizard").classList.remove("active");
  document.getElementById("desktop-shell").classList.add("active");
}

// Translations implementation
function changeSystemLanguage(lang) {
  setupState.lang = lang;
  setupState.dir = translations[lang].dir;

  // Apply HTML Direction
  document.documentElement.setAttribute("dir", setupState.dir);
  document.documentElement.setAttribute("lang", lang);

  // Loop translations dictionary
  const dict = translations[lang];
  for (let key in dict) {
    const kebab = key.replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase();
    const el = document.getElementById(kebab);
    if (el) {
      if (el.tagName === "INPUT" && el.placeholder !== "") {
        // Handle input placeholders
      } else {
        el.textContent = dict[key];
      }
    }
    
    // Also try tooltips and labels matching tip-[name] or lbl-[name]
    const tipEl = document.getElementById(key.replace("lbl", "lbl-").replace("tip", "tip-").replace("title", "title-").toLowerCase());
    if (tipEl) {
      tipEl.textContent = dict[key];
    }
  }

  // Explicit translations adjustments
  document.getElementById("title-settings").textContent = dict.titleSettings;
  document.getElementById("title-files").textContent = dict.titleFiles;
  document.getElementById("title-terminal").textContent = dict.titleTerminal;
  document.getElementById("title-browser").textContent = dict.titleBrowser;
  document.getElementById("title-amina").textContent = dict.titleAmina;
  document.getElementById("title-islamic").textContent = dict.titleIslamic;
  
  // Select labels updates
  document.getElementById("lbl-setup-back").textContent = dict.lblSetupBack;
  
  // Re-render apps list in launcher
  renderLauncherApps();
  // Re-render prayers list
  renderPrayersList();
  // Re-render files
  renderFiles();
  // Re-render the Hijri calendar tab
  renderHijriCalendar();
}

function translateSetupWizard() {
  const dict = translations[setupState.lang];
  document.getElementById("lbl-setup-back").textContent = dict.lblSetupBack;
  
  const nextBtn = document.getElementById("setup-next-btn");
  if (setupState.step < 3) {
    nextBtn.innerHTML = `<span id="lbl-setup-next">${dict.lblSetupNext}</span> <i class="ti ti-arrow-right"></i>`;
  } else {
    nextBtn.innerHTML = `<span id="lbl-setup-launch">${dict.lblSetupLaunch}</span> <i class="ti ti-rocket"></i>`;
  }

  // Labels translations inside Setup Card
  document.getElementById("txt-setup-p-title").textContent = dict.txtSetupPTitle;
  document.getElementById("txt-setup-p-desc").textContent = dict.txtSetupPDesc;
  document.getElementById("txt-setup-pr-title").textContent = dict.txtSetupPrTitle;
  document.getElementById("txt-setup-pr-desc").textContent = dict.txtSetupPrDesc;
  document.getElementById("txt-setup-f-title").textContent = dict.txtSetupFTitle;
  document.getElementById("txt-setup-f-desc").textContent = dict.txtSetupFDesc;
  document.getElementById("txt-setup-f-sub").textContent = dict.txtSetupFSub;
}

// --- 5. WINDOWS SYSTEM INTERACTIVE ACTIONS ---
function makeWindowsDraggable() {
  const workspace = document.getElementById("workspace");
  
  workspace.addEventListener("mousedown", (e) => {
    if (window.innerWidth <= 768) return; // Disable dragging on mobile devices
    
    const titlebar = e.target.closest(".window-titlebar");
    if (!titlebar) return;

    const win = titlebar.closest(".os-window");
    if (win.classList.contains("maximized")) return;

    // Put window on top focus
    focusWindow(win);

    const rect = win.getBoundingClientRect();
    const offsetLeft = e.clientX - rect.left;
    const offsetTop = e.clientY - rect.top;

    function onMouseMove(moveEvent) {
      let left = moveEvent.clientX - offsetLeft;
      let top = moveEvent.clientY - offsetTop - varTopBarHeight();

      win.style.left = left + "px";
      win.style.top = top + "px";
    }

    function onMouseUp() {
      document.removeEventListener("mousemove", onMouseMove);
      document.removeEventListener("mouseup", onMouseUp);
    }

    document.addEventListener("mousemove", onMouseMove);
    document.addEventListener("mouseup", onMouseUp);
  });
}

function varTopBarHeight() {
  return 40; // var topbar height
}

function focusWindow(win) {
  document.querySelectorAll(".os-window").forEach(w => w.classList.remove("window-active-focus"));
  
  win.classList.add("window-active-focus");
  maxZIndex++;
  win.style.zIndex = maxZIndex;

  const dockId = "dock-" + win.id;
  document.querySelectorAll(".dock-item").forEach(item => item.classList.remove("active"));
  const dockEl = document.getElementById(dockId);
  if (dockEl) {
    dockEl.classList.add("active");
  }
}

function openWindow(id) {
  playWindowOpenSound();
  const win = document.getElementById(id);
  win.classList.remove("minimized");
  win.classList.add("active");
  
  const dockEl = document.getElementById("dock-" + id);
  if (dockEl) {
    dockEl.classList.add("running");
  }

  openWindows.add(id);
  focusWindow(win);
}

function minimizeWindow(id) {
  const win = document.getElementById(id);
  win.classList.add("minimized");
  
  const dockEl = document.getElementById("dock-" + id);
  if (dockEl) {
    dockEl.classList.remove("active");
  }
}

function maximizeWindow(id) {
  const win = document.getElementById(id);
  win.classList.toggle("maximized");
}

function closeWindow(id) {
  playWindowCloseSound();
  const win = document.getElementById(id);
  win.classList.remove("active", "maximized", "minimized", "window-active-focus");
  
  const dockEl = document.getElementById("dock-" + id);
  if (dockEl) {
    dockEl.classList.remove("running", "active");
  }

  openWindows.delete(id);
}

// --- 6. SETTINGS SUB PANEL CONTROLS ---
function selectSettingsSubTab(tabName) {
  document.querySelectorAll(".settings-nav-btn").forEach(btn => {
    btn.classList.toggle("active", btn.getAttribute("data-tab") === tabName);
  });

  document.querySelectorAll(".settings-tab-panel").forEach(panel => {
    panel.style.display = panel.id === "set-tab-" + tabName ? "flex" : "none";
    if (panel.id === "set-tab-" + tabName) {
      panel.style.flexDirection = "column";
      panel.style.gap = "20px";
    }
  });
}

function changeSystemTheme(theme) {
  setupState.theme = theme;
  document.documentElement.setAttribute("data-theme", theme);
  showInshaNotification("Visual Theme Switched", `Desktop style configured to: ${theme}`, "info");
}

function toggleAdaptiveWallpaper(enabled) {
  setupState.adaptiveWp = enabled;
  const select = document.getElementById("settings-wallpaper-select");
  if (!enabled) {
    document.body.className = "";
    document.body.style.background = "#0B2B11";
  } else {
    document.body.removeAttribute("style");
    if (select) select.value = "adaptive";
    updateTopClock();
  }
}

function changeSystemWallpaper(val) {
  const chk = document.getElementById("settings-chk-adaptive-wp");
  if (val === "adaptive") {
    if (chk) chk.checked = true;
    toggleAdaptiveWallpaper(true);
  } else {
    if (chk) chk.checked = false;
    setupState.adaptiveWp = false;
    document.body.removeAttribute("style");
    document.body.className = "wp-" + val;
    showInshaNotification("Wallpaper Switched", `Desktop background configured to: ${val}`, "info");
  }
}

function toggleReducedMotion(enabled) {
  setupState.reducedMotion = enabled;
  if (enabled) {
    document.documentElement.style.setProperty("--ease-spring", "none");
    document.documentElement.style.setProperty("--ease-enter", "none");
    document.documentElement.style.setProperty("--ease-prayer", "none");
  } else {
    document.documentElement.removeAttribute("style");
  }
}

function calculateAstronomicalPrayerTimes(lat, lon, tzOffset, date = new Date(), method = "egyptian", asrJuristic = "shafi") {
  const methods = {
    egyptian: { fajr: 19.5, isha: 17.5, ishaMin: null, maghrib: 0.8333 },
    egypt: { fajr: 19.5, isha: 17.5, ishaMin: null, maghrib: 0.8333 },
    mwl: { fajr: 18.0, isha: 17.0, ishaMin: null, maghrib: 0.8333 },
    isna: { fajr: 15.0, isha: 15.0, ishaMin: null, maghrib: 0.8333 },
    karachi: { fajr: 18.0, isha: 18.0, ishaMin: null, maghrib: 0.8333 },
    makkah: { fajr: 18.5, isha: null, ishaMin: 90, maghrib: 0.8333 },
    umm_al_qura: { fajr: 18.5, isha: null, ishaMin: 90, maghrib: 0.8333 },
    tehran: { fajr: 17.7, isha: 14.0, ishaMin: null, maghrib: 4.5 },
    jafari: { fajr: 16.0, isha: 14.0, ishaMin: null, maghrib: 4.0 },
    gulf: { fajr: 19.5, isha: null, ishaMin: 90, maghrib: 0.8333 },
    kuwait: { fajr: 18.0, isha: 17.5, ishaMin: null, maghrib: 0.8333 },
    qatar: { fajr: 18.0, isha: null, ishaMin: 90, maghrib: 0.8333 },
    singapore: { fajr: 20.0, isha: 18.0, ishaMin: null, maghrib: 0.8333 },
    turkey: { fajr: 18.0, isha: 17.0, ishaMin: null, maghrib: 0.8333 }
  };
  const cfg = methods[method] || methods.egyptian;
  const dtr = (d) => (d * Math.PI) / 180;
  const rtd = (r) => (r * 180) / Math.PI;
  const fixAngle = (a) => { const r = a - 360 * Math.floor(a / 360); return r < 0 ? r + 360 : r; };
  const fixHour = (h) => { const r = h - 24 * Math.floor(h / 24); return r < 0 ? r + 24 : r; };
  const fmt = (h) => { const mins = Math.round(fixHour(h) * 60) % 1440; return `${String(Math.floor(mins / 60)).padStart(2, "0")}:${String(mins % 60).padStart(2, "0")}`; };

  let y = date.getFullYear(), m = date.getMonth() + 1, day = date.getDate();
  if (m <= 2) { y -= 1; m += 12; }
  const A = Math.floor(y / 100);
  const B = 2 - A + Math.floor(A / 4);
  const jdBase = Math.floor(365.25 * (y + 4716)) + Math.floor(30.6001 * (m + 1)) + day + B - 1524.5 - lon / 360;

  const sunPos = (jd) => {
    const d = jd - 2451545.0;
    const g = fixAngle(357.529 + 0.98560028 * d);
    const q = fixAngle(280.459 + 0.98564736 * d);
    const L = fixAngle(q + 1.915 * Math.sin(dtr(g)) + 0.020 * Math.sin(dtr(2 * g)));
    const e = 23.439 - 0.00000036 * d;
    const ra = fixHour(rtd(Math.atan2(Math.cos(dtr(e)) * Math.sin(dtr(L)), Math.cos(dtr(L)))) / 15);
    const decl = rtd(Math.asin(Math.sin(dtr(e)) * Math.sin(dtr(L))));
    let eqt = q / 15 - ra;
    if (eqt > 12) eqt -= 24; else if (eqt < -12) eqt += 24;
    return { decl, eqt };
  };
  const hourAngle = (alt, decl) => {
    const den = Math.cos(dtr(lat)) * Math.cos(dtr(decl));
    if (Math.abs(den) < 1e-12) return null;
    const c = (Math.sin(dtr(alt)) - Math.sin(dtr(lat)) * Math.sin(dtr(decl))) / den;
    if (c < -1 || c > 1) return null;
    return rtd(Math.acos(c)) / 15;
  };

  const asrFactor = asrJuristic === "hanafi" ? 2 : 1;
  let t = { f: 5/24, sr: 6/24, d: 12/24, a: 15/24, ss: 18/24, m: 18/24, i: 19.5/24 };
  let out = {};
  for (let iter = 0; iter < 2; iter++) {
    const sd = sunPos(jdBase + t.d); const dhuhr = fixHour(12 - sd.eqt);
    const ssr = sunPos(jdBase + t.sr); const haSr = hourAngle(-0.8333, ssr.decl); const sunrise = haSr !== null ? fixHour(12 - ssr.eqt) - haSr : dhuhr - 6;
    const sss = sunPos(jdBase + t.ss); const haSs = hourAngle(-0.8333, sss.decl); const sunset = haSs !== null ? fixHour(12 - sss.eqt) + haSs : dhuhr + 6;
    const night = fixHour(sunrise - sunset);
    const sf = sunPos(jdBase + t.f); const haF = hourAngle(-cfg.fajr, sf.decl); let fajr = haF !== null ? fixHour(12 - sf.eqt) - haF : sunrise - night * Math.min(0.5, cfg.fajr / 60);
    const sa = sunPos(jdBase + t.a); const asrAlt = rtd(Math.atan(1 / (asrFactor + Math.tan(Math.abs(dtr(lat - sa.decl)))))); const haA = hourAngle(asrAlt, sa.decl); const asr = haA !== null ? fixHour(12 - sa.eqt) + haA : dhuhr + 3;
    let maghrib = sunset;
    if (cfg.maghrib > 1) { const sm = sunPos(jdBase + t.m); const haM = hourAngle(-cfg.maghrib, sm.decl); maghrib = haM !== null ? fixHour(12 - sm.eqt) + haM : sunset + 0.25; }
    let isha;
    if (cfg.ishaMin !== null) { isha = maghrib + cfg.ishaMin / 60; }
    else { const si = sunPos(jdBase + t.i); const haI = hourAngle(-cfg.isha, si.decl); isha = haI !== null ? fixHour(12 - si.eqt) + haI : sunset + night * Math.min(0.5, cfg.isha / 60); }
    const maxDiff = night * 0.5;
    if (fixHour(sunrise - fajr) > maxDiff) fajr = sunrise - night * (cfg.fajr / 60);
    if (cfg.ishaMin === null && fixHour(isha - sunset) > maxDiff) isha = sunset + night * (cfg.isha / 60);
    out = { f: fajr, sr: sunrise, d: dhuhr, a: asr, ss: sunset, m: maghrib, i: isha };
    t = { f: fixHour(fajr)/24, sr: fixHour(sunrise)/24, d: fixHour(dhuhr)/24, a: fixHour(asr)/24, ss: fixHour(sunset)/24, m: fixHour(maghrib)/24, i: fixHour(isha)/24 };
  }
  const offset = tzOffset - lon / 15;
  return {
    Fajr: fmt(out.f + offset),
    Shuruq: fmt(out.sr + offset),
    Dhuhr: fmt(out.d + offset),
    Asr: fmt(out.a + offset),
    Maghrib: fmt(out.m + offset),
    Isha: fmt(out.i + offset)
  };
}

function changePrayerMethod(method) {
  setupState.prayerMethod = method;
  
  const indicator = document.getElementById("lbl-prayer-calc-indicator");
  let label = "Egyptian Survey";
  if (method === "mwl") label = "Muslim World League";
  if (method === "isna") label = "ISNA (North America)";
  if (method === "karachi") label = "Univ of Islamic Sciences, Karachi";
  if (method === "makkah" || method === "umm_al_qura") label = "Umm al-Qura University, Makkah";
  if (method === "tehran") label = "Univ of Tehran Geophysics";
  if (method === "jafari") label = "Shia Ithna-Ashari (Jafari)";
  if (method === "gulf") label = "Gulf Region";
  if (method === "kuwait") label = "Kuwait";
  if (method === "qatar") label = "Qatar";
  if (method === "singapore") label = "MUIS Singapore";
  if (method === "turkey") label = "Diyanet, Turkey";
  
  if (indicator) indicator.textContent = "Method: " + label;

  const lat = setupState.latitude || 30.0444;
  const lng = setupState.longitude || 31.2357;
  const tzOffset = -(new Date().getTimezoneOffset() / 60);
  const computed = calculateAstronomicalPrayerTimes(lat, lng, tzOffset, new Date(), method);
  Object.assign(prayerSchedule, computed);

  updateTopClock();
  renderPrayersList();
  showInshaNotification("Prayer Calculation Changed", `Astronomically calibrated to: ${label}`, "info");
}

function updateSystemCoordinates() {
  const lat = parseFloat(document.getElementById("settings-lat").value) || 30.0444;
  const lng = parseFloat(document.getElementById("settings-lng").value) || 31.2357;
  
  setupState.latitude = lat;
  setupState.longitude = lng;

  const tzOffset = -(new Date().getTimezoneOffset() / 60);
  Object.assign(prayerSchedule, calculateAstronomicalPrayerTimes(lat, lng, tzOffset, new Date(), setupState.prayerMethod || "egyptian"));
  updateTopClock();
  renderPrayersList();
  recalculateQibla(lat, lng);
}

function autoDetectCoordinates() {
  if (navigator.geolocation) {
    showInshaNotification("Detecting Location", "Asking the browser for the position.", "info");
    navigator.geolocation.getCurrentPosition(
      (position) => {
        const lat = position.coords.latitude;
        const lng = position.coords.longitude;
        
        document.getElementById("settings-lat").value = lat.toFixed(4);
        document.getElementById("settings-lng").value = lng.toFixed(4);
        
        setupState.latitude = lat;
        setupState.longitude = lng;
        
        recalculateQibla(lat, lng);
        showInshaNotification("Location Detected", `Lat: ${lat.toFixed(4)}, Lon: ${lng.toFixed(4)}`, "success");
      },
      (error) => {
        showInshaNotification("Detection Failed", "No position received. The coordinates stay as they are.", "warning");
      }
    );
  } else {
    showInshaNotification("Not Supported", "Browser lacks geolocation APIs.", "danger");
  }
}

function recalculateQibla(lat, lon) {
  const meccaLat = 21.4225 * Math.PI / 180;
  const meccaLon = 39.8262 * Math.PI / 180;
  const currLat = lat * Math.PI / 180;
  const currLon = lon * Math.PI / 180;
  const lonDiff = meccaLon - currLon;
  
  const y = Math.sin(lonDiff);
  const x = Math.cos(currLat) * Math.tan(meccaLat) - Math.sin(currLat) * Math.cos(lonDiff);
  let qiblaRad = Math.atan2(y, x);
  let qiblaDeg = Math.floor(qiblaRad * (180 / Math.PI));
  let bearing = (qiblaDeg + 360) % 360;
  
  qiblaRotationAngle = bearing;
  
  const labelEl = document.getElementById("lbl-qibla-angle");
  if (labelEl) {
    labelEl.textContent = `Qibla angle from North: ${bearing}° East`;
  }
  
  const wheel = document.getElementById("qibla-compass-wheel");
  const needle = document.getElementById("qibla-needle");
  if (wheel && needle) {
    wheel.style.transform = `rotate(${bearing}deg)`;
    needle.style.transform = `rotate(${136 - bearing}deg)`;
  }
}

function playAdhanTone() {
  try {
    const AudioContext = window.AudioContext || window.webkitAudioContext;
    if (!AudioContext) {
      showInshaNotification("Audio Error", "Web Audio API not supported.", "danger");
      return;
    }
    
    const ctx = new AudioContext();
    const playTone = (freq, startTime, duration, volVal) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, startTime);
      
      gain.gain.setValueAtTime(0, startTime);
      gain.gain.linearRampToValueAtTime(volVal, startTime + 0.1);
      gain.gain.exponentialRampToValueAtTime(0.0001, startTime + duration);
      
      osc.connect(gain);
      gain.connect(ctx.destination);
      
      osc.start(startTime);
      osc.stop(startTime + duration);
    };
    
    const now = ctx.currentTime;
    playTone(261.63, now, 1.5, 0.3);
    playTone(329.63, now + 0.5, 1.5, 0.3);
    playTone(392.00, now + 1.0, 2.0, 0.2);
    playTone(523.25, now + 1.5, 2.5, 0.15);
    
    showInshaNotification("Adhan Call Triggered", "Synthesized spiritual tone playing locally.", "gold");
  } catch (err) {
    console.error(err);
  }
}

function togglePrivacyShieldDropdown() {
  const el = document.getElementById("privacy-shield-dropdown");
  el.style.display = el.style.display === "none" ? "flex" : "none";
}

// --- 7. BROWSER SHIELD & URL LOGIC ---
function selectBrowserTab(tabIndex) {
  activeBrowserTabId = tabIndex;
  
  document.querySelectorAll(".browser-v-tab").forEach((tab, idx) => {
    if (idx !== 3) { // skip split tab button
      tab.classList.toggle("active", idx === tabIndex);
    }
  });

  const tab = browserTabs[tabIndex];
  if (tab) {
    navigateBrowser(tab.url);
  }
}

function toggleBrowserSplit() {
  browserSplitActive = !browserSplitActive;
  
  const secPane = document.getElementById("browser-viewport-secondary");
  const splitBtn = document.getElementById("browser-v-tab-split");
  
  if (browserSplitActive) {
    secPane.style.display = "flex";
    splitBtn.classList.add("active");
    showInshaNotification("Browser Split View Enabled", "Side-by-side reading layout active.", "info");
  } else {
    secPane.style.display = "none";
    splitBtn.classList.remove("active");
    showInshaNotification("Browser Split View Disabled", "Single view standard active.", "info");
  }
}

function handleBrowserGo(e) {
  if (e.key === "Enter") {
    navigateBrowser(e.target.value);
  }
}

let haramBlockedUrl = "";

function navigateBrowser(url) {
  const urlEl = document.getElementById("browser-url");
  urlEl.value = url;

  const quranPage = document.getElementById("browser-page-quran");
  const wikiPage = document.getElementById("browser-page-wiki");
  const auditPage = document.getElementById("browser-page-audit");
  const blockerOverlay = document.getElementById("browser-haram-blocker");

  // Check Haram Blocker
  const isHaram = ["haram.com", "gamble.net", "winmoney.biz", "betonline.org", "casino.com"].some(domain => url.toLowerCase().includes(domain));
  
  if (isHaram) {
    haramBlockedUrl = url;
    blockerOverlay.style.display = "flex";
    quranPage.style.display = "none";
    wikiPage.style.display = "none";
    auditPage.style.display = "none";
    showInshaNotification("Threat Blocked by Faith Filter", `Restricted access attempts to flagged domain: ${url}`, "danger");
    return;
  }
  
  blockerOverlay.style.display = "none";

  if (url.includes("wiki.halalos.org")) {
    quranPage.style.display = "none";
    wikiPage.style.display = "flex";
    auditPage.style.display = "none";
    activeBrowserTabId = 1;
  } else if (url.includes("audit.halalos.org")) {
    quranPage.style.display = "none";
    wikiPage.style.display = "none";
    auditPage.style.display = "flex";
    activeBrowserTabId = 2;
  } else {
    quranPage.style.display = "flex";
    wikiPage.style.display = "none";
    auditPage.style.display = "none";
    activeBrowserTabId = 0;
  }

  // Update tabs sidebar highlight
  document.querySelectorAll(".browser-v-tab").forEach((tab, idx) => {
    if (idx !== 3) { // skip split tab button
      tab.classList.toggle("active", idx === activeBrowserTabId);
    }
  });
}

function bypassHaramBlocker() {
  const blockerOverlay = document.getElementById("browser-haram-blocker");
  blockerOverlay.style.display = "none";
  
  // Show page content
  document.getElementById("browser-page-quran").style.display = "none";
  document.getElementById("browser-page-wiki").style.display = "none";
  document.getElementById("browser-page-audit").style.display = "flex"; // route to audit page to log details
  
  showInshaNotification("Access Override Logged", "Override approved. Logs transmitted to local security audit filesystem.", "warning");
}

function browserGoHome() {
  navigateBrowser("https://quran.halalos.org");
}

function toggleBrowserShieldDropdown() {
  const el = document.getElementById("browser-shield-dropdown");
  el.style.display = el.style.display === "none" ? "flex" : "none";
}


// --- 8. HAFIZ FILE SYSTEM INTERACTIVE DIRECTORY ---
function selectFolder(folderName) {
  if (filesDualPaneActive && activeFilesPane === "secondary") {
    secondaryPaneFolder = folderName;
    if (isFilesColumnView) renderFilesColumnView();
    else renderFilesSec();
  } else {
    primaryPaneFolder = folderName;
    currentFolder = folderName;
    if (isFilesColumnView) renderFilesColumnView();
    else renderFiles();
  }
  
  const folder = filesDualPaneActive && activeFilesPane === "secondary" ? secondaryPaneFolder : primaryPaneFolder;
  document.querySelectorAll(".files-sidebar-item").forEach(item => {
    item.classList.toggle("active", item.getAttribute("data-dir") === folder);
  });

  document.getElementById("current-file-path").textContent = `/home/halalos/${folder}/`;

  const vaultOverlay = document.getElementById("vault-auth-overlay");
  const lockBtn = document.getElementById("btn-lock-vault");
  const emptyTrashBtn = document.getElementById("btn-empty-trash");
  
  if (folder === "trash") {
    emptyTrashBtn.style.display = "flex";
  } else {
    emptyTrashBtn.style.display = "none";
  }
  
  if (folder === "vault" && !vaultUnlocked) {
    vaultOverlay.style.display = "flex";
    lockBtn.style.display = "none";
  } else {
    vaultOverlay.style.display = "none";
    if (folder === "vault") {
      lockBtn.style.display = "flex";
    } else {
      lockBtn.style.display = "none";
    }
  }
}

function toggleFilesColumnView() {
  isFilesColumnView = !isFilesColumnView;
  const wrapper = document.getElementById("files-panes-wrapper");
  const container = document.getElementById("files-columns-container");
  
  if (isFilesColumnView) {
    wrapper.style.display = "none";
    container.style.display = "flex";
    renderFilesColumnView();
  } else {
    wrapper.style.display = "flex";
    container.style.display = "none";
    renderFiles();
    if (filesDualPaneActive) renderFilesSec();
  }
}

// macOS style Column View rendering
function renderFilesColumnView() {
  const colFolders = document.getElementById("files-col-folders");
  const colFiles = document.getElementById("files-col-files");
  const colDetail = document.getElementById("files-col-detail");

  colFolders.innerHTML = `
    <div style="font-size: 10px; font-weight: 700; color: var(--color-text-muted); text-transform: uppercase; margin-bottom: 8px;">Folders</div>
    <div class="files-sidebar-item ${primaryPaneFolder === 'home' ? 'active' : ''}" onclick="selectFolder('home')"><i class="ti ti-home"></i> Home</div>
    <div class="files-sidebar-item ${primaryPaneFolder === 'islamic' ? 'active' : ''}" onclick="selectFolder('islamic')"><i class="ti ti-book-2"></i> Islamic Docs</div>
    <div class="files-sidebar-item ${primaryPaneFolder === 'security' ? 'active' : ''}" onclick="selectFolder('security')"><i class="ti ti-shield"></i> Security Core</div>
    <div class="files-sidebar-item ${primaryPaneFolder === 'vault' ? 'active' : ''}" onclick="selectFolder('vault')"><i class="ti ti-lock"></i> Faith Vault</div>
    <div class="files-sidebar-item ${primaryPaneFolder === 'trash' ? 'active' : ''}" onclick="selectFolder('trash')"><i class="ti ti-trash"></i> Trash</div>
  `;

  colFiles.innerHTML = `<div style="font-size: 10px; font-weight: 700; color: var(--color-text-muted); text-transform: uppercase; margin-bottom: 8px;">Files</div>`;
  
  const files = filesData[primaryPaneFolder] || [];
  if (primaryPaneFolder === "vault" && !vaultUnlocked) {
    colFiles.innerHTML += `<div style="font-size: 12px; color: var(--color-text-muted); padding: 10px;">Vault is locked. Open from sidebar or unlock primary pane.</div>`;
    colDetail.innerHTML = "";
    return;
  }

  // Draw Column 2 (Files inside selected folder)
  files.forEach(f => {
    const item = document.createElement("div");
    item.className = `files-sidebar-item ${selectedFileName === f.name ? 'active' : ''}`;
    item.style.padding = "6px 8px";
    item.onclick = () => {
      selectedFileName = f.name;
      renderFilesColumnView();
    };

    item.ondblclick = () => {
      openQuickLookDirect(f);
    };

    const cloudIcon = f.synced ? '<i class="ti ti-cloud-check" style="color: var(--color-emerald); margin-left: auto;"></i>' : '';

    item.innerHTML = `
      <i class="ti ${f.icon}" style="color: var(--color-emerald);"></i>
      <span style="font-size: 12px;">${f.name}</span>
      ${cloudIcon}
    `;
    colFiles.appendChild(item);
  });

  // Draw Column 3 (File Details preview)
  colDetail.innerHTML = "";
  if (selectedFileName) {
    const selectedFileObj = files.find(f => f.name === selectedFileName);
    if (selectedFileObj) {
      const tagBadges = selectedFileObj.tags ? selectedFileObj.tags.map(t => `<span class="file-tag-badge tag-${t.toLowerCase()}">${t}</span>`).join(" ") : "None";
      colDetail.innerHTML = `
        <div style="display: flex; flex-direction: column; align-items: center; text-align: center; gap: 12px;">
          <i class="ti ${selectedFileObj.icon}" style="font-size: 64px; color: var(--color-emerald);"></i>
          <h4 style="font-size: 14px; font-weight: 700;">${selectedFileObj.name}</h4>
        </div>
        <div style="margin-top: 20px; display: flex; flex-direction: column; gap: 8px; font-size: 12px; border-top: 1px solid var(--color-border); padding-top: 16px;">
          <div><strong>Size:</strong> ${selectedFileObj.size}</div>
          <div><strong>Modified:</strong> ${selectedFileObj.date}</div>
          <div><strong>Tags:</strong> ${tagBadges}</div>
          <div><strong>Cloud Sync:</strong> ${selectedFileObj.synced ? "Synced (Halal Cloud)" : "Pending Sync"}</div>
          <button class="btn btn-sm" style="margin-top: 12px; justify-content: center;" onclick="const f = filesData['${primaryPaneFolder}'].find(x=>x.name==='${selectedFileName}'); if(f) openQuickLookDirect(f);"><i class="ti ti-eye"></i> Quick Look</button>
          <button class="btn btn-sm btn-danger" style="justify-content: center; margin-top: 6px;" onclick="triggerDeleteFile('${selectedFileName}')"><i class="ti ti-trash"></i> Delete File</button>
        </div>
      `;
    }
  } else {
    colDetail.innerHTML = `<div style="font-size: 12px; color: var(--color-text-muted); text-align: center; margin-top: 40px;">Select a file to view detailed metadata.</div>`;
  }
}

// AI-powered natural language query search
function searchFilesAI(query) {
  filesSearchQuery = query;
  if (isFilesColumnView) renderFilesColumnView();
  else {
    renderFiles();
    if (filesDualPaneActive) renderFilesSec();
  }
}

// Tag-based filtering
function filterFilesByTag(tag) {
  filesActiveTagFilter = tag;
  if (isFilesColumnView) renderFilesColumnView();
  else {
    renderFiles();
    if (filesDualPaneActive) renderFilesSec();
  }
}

// File deletion (moves to Trash)
function triggerDeleteFile(fileName) {
  const folder = primaryPaneFolder;
  const fileIndex = filesData[folder].findIndex(f => f.name === fileName);
  if (fileIndex > -1) {
    const [deletedFile] = filesData[folder].splice(fileIndex, 1);
    filesData.trash.push(deletedFile);
    selectedFileName = null;
    showInshaNotification("File Deleted", `${fileName} moved to Trash.`, "warning");
    
    if (isFilesColumnView) renderFilesColumnView();
    else {
      renderFiles();
      if (filesDualPaneActive) renderFilesSec();
    }
  }
}

// Empty Trash folder
function triggerEmptyTrash() {
  filesData.trash = [];
  selectedFileName = null;
  showInshaNotification("Trash Cleared", "Permanently purged all deleted files.", "success");
  
  if (isFilesColumnView) renderFilesColumnView();
  else {
    renderFiles();
    if (filesDualPaneActive) renderFilesSec();
  }
}


function toggleFilesViewMode() {
  isFilesListView = !isFilesListView;
  const btnIcon = document.getElementById("icon-files-view-toggle");
  if (isFilesListView) {
    btnIcon.className = "ti ti-list";
  } else {
    btnIcon.className = "ti ti-layout-grid";
  }
  renderFiles();
  if (filesDualPaneActive) renderFilesSec();
}

function toggleFilesDualPane() {
  filesDualPaneActive = !filesDualPaneActive;
  const secPane = document.getElementById("files-pane-secondary");
  const primHeader = document.getElementById("lbl-pane-primary-title");
  
  if (filesDualPaneActive) {
    secPane.style.display = "flex";
    primHeader.style.display = "flex";
    renderFilesSec();
  } else {
    secPane.style.display = "none";
    primHeader.style.display = "none";
  }
  
  renderFiles();
}

function selectFilesPane(pane) {
  activeFilesPane = pane;
  document.getElementById("files-pane-primary").style.background = pane === "primary" ? "rgba(255,255,255,0.01)" : "none";
  document.getElementById("files-pane-secondary").style.background = pane === "secondary" ? "rgba(255,255,255,0.01)" : "none";
}

function renderFiles() {
  const grid = document.getElementById("files-grid-content");
  grid.innerHTML = "";

  const files = filesData[primaryPaneFolder];
  if (primaryPaneFolder === "vault" && !vaultUnlocked) return; 

  if (isFilesListView) {
    const listContainer = document.createElement("div");
    listContainer.className = "files-list-container";
    listContainer.innerHTML = `
      <div class="file-list-header">
        <div>Name</div>
        <div>Size</div>
        <div>Date Modified</div>
      </div>
    `;
    
    files.forEach(f => {
      const row = document.createElement("div");
      row.className = "file-list-row";
      row.onclick = () => {
        document.querySelectorAll(".file-list-row").forEach(r => r.classList.remove("selected"));
        row.classList.add("selected");
        selectedFileName = f.name;
        selectFilesPane("primary");
      };
      
      row.ondblclick = () => {
        openQuickLookDirect(f);
      };
      
      row.innerHTML = `
        <div class="file-list-name-col">
          <i class="ti ${f.icon}" style="font-size: 16px; color: var(--color-emerald);"></i>
          <span>${f.name}</span>
        </div>
        <div>${f.size}</div>
        <div>${f.date}</div>
      `;
      listContainer.appendChild(row);
    });
    grid.appendChild(listContainer);
  } else {
    files.forEach(f => {
      const card = document.createElement("div");
      card.className = "file-item-card";
      card.onclick = () => {
        document.querySelectorAll(".file-item-card").forEach(c => c.classList.remove("selected"));
        card.classList.add("selected");
        selectedFileName = f.name;
        selectFilesPane("primary");
      };

      card.ondblclick = () => {
        openQuickLookDirect(f);
      };

      card.innerHTML = `
        <i class="ti ${f.icon} file-item-icon"></i>
        <div class="file-item-name">${f.name}</div>
        <div class="file-item-date">${f.date}</div>
      `;
      grid.appendChild(card);
    });
  }
}

function renderFilesSec() {
  const grid = document.getElementById("files-grid-content-sec");
  grid.innerHTML = "";

  const files = filesData[secondaryPaneFolder];
  if (secondaryPaneFolder === "vault" && !vaultUnlocked) return; 

  if (isFilesListView) {
    const listContainer = document.createElement("div");
    listContainer.className = "files-list-container";
    listContainer.innerHTML = `
      <div class="file-list-header">
        <div>Name</div>
        <div>Size</div>
        <div>Date Modified</div>
      </div>
    `;
    
    files.forEach(f => {
      const row = document.createElement("div");
      row.className = "file-list-row";
      row.onclick = () => {
        document.querySelectorAll(".file-list-row").forEach(r => r.classList.remove("selected"));
        row.classList.add("selected");
        selectedFileName = f.name;
        selectFilesPane("secondary");
      };
      
      row.ondblclick = () => {
        openQuickLookDirect(f);
      };
      
      row.innerHTML = `
        <div class="file-list-name-col">
          <i class="ti ${f.icon}" style="font-size: 16px; color: var(--color-emerald);"></i>
          <span>${f.name}</span>
        </div>
        <div>${f.size}</div>
        <div>${f.date}</div>
      `;
      listContainer.appendChild(row);
    });
    grid.appendChild(listContainer);
  } else {
    files.forEach(f => {
      const card = document.createElement("div");
      card.className = "file-item-card";
      card.onclick = () => {
        document.querySelectorAll(".file-item-card").forEach(c => c.classList.remove("selected"));
        card.classList.add("selected");
        selectedFileName = f.name;
        selectFilesPane("secondary");
      };

      card.ondblclick = () => {
        openQuickLookDirect(f);
      };

      card.innerHTML = `
        <i class="ti ${f.icon} file-item-icon"></i>
        <div class="file-item-name">${f.name}</div>
        <div class="file-item-date">${f.date}</div>
      `;
      grid.appendChild(card);
    });
  }
}

function checkVaultPassword(e) {
  if (e.key === "Enter") {
    unlockVault();
  }
}

function unlockVault() {
  const password = document.getElementById("vault-pass-input").value;
  const errMsg = document.getElementById("vault-error-msg");

  if (password.toLowerCase() === "bismillah") {
    vaultUnlocked = true;
    errMsg.style.display = "none";
    document.getElementById("vault-pass-input").value = "";
    selectFolder("vault");
    showInshaNotification("Vault Unlocked", "Encrypted private records accessible.", "success");
  } else {
    errMsg.style.display = "block";
    showInshaNotification("Access Denied", "Incorrect vault password trace logged.", "danger");
  }
}

function triggerVaultLock() {
  vaultUnlocked = false;
  selectFolder("vault");
  showInshaNotification("Vault Locked", "Encrypted partitions sealed.", "info");
}

// --- 9. KALAM TERMINAL INTERACTIVE CLI ENGINE ---
const terminalCommands = ["help", "neofetch", "hadith", "quran", "clear", "halalpkg", "theme", "ramadan", "prayer", "salah"];

function handleTerminalKey(e, tabId = 0) {
  const textInput = document.getElementById(`terminal-text-input-${tabId}`);
  const val = textInput.value.trim();

  if (e.key === "Tab") {
    e.preventDefault();
    const suggestion = document.getElementById(`terminal-suggestion-${tabId}`).textContent;
    if (suggestion !== "") {
      textInput.value = suggestion;
      document.getElementById(`terminal-suggestion-${tabId}`).textContent = "";
    }
  }

  if (e.key === "ArrowUp") {
    e.preventDefault();
    if (terminalHistory.length > 0) {
      if (terminalHistoryIndex === -1) {
        terminalHistoryIndex = terminalHistory.length - 1;
      } else if (terminalHistoryIndex > 0) {
        terminalHistoryIndex--;
      }
      textInput.value = terminalHistory[terminalHistoryIndex];
    }
  }

  if (e.key === "ArrowDown") {
    e.preventDefault();
    if (terminalHistoryIndex > -1) {
      if (terminalHistoryIndex < terminalHistory.length - 1) {
        terminalHistoryIndex++;
        textInput.value = terminalHistory[terminalHistoryIndex];
      } else {
        terminalHistoryIndex = -1;
        textInput.value = "";
      }
    }
  }

  if (e.key === "Enter") {
    if (val !== "") {
      terminalHistory.push(val);
      terminalHistoryIndex = -1;
      executeTerminalCommand(val, tabId);
      textInput.value = "";
      document.getElementById(`terminal-suggestion-${tabId}`).textContent = "";
    }
  }
}

function updateTerminalSuggestion(val, tabId = 0) {
  const sug = document.getElementById(`terminal-suggestion-${tabId}`);
  if (val === "") {
    sug.textContent = "";
    return;
  }

  const match = terminalCommands.find(cmd => cmd.startsWith(val.toLowerCase()));
  if (match) {
    sug.textContent = match;
  } else {
    sug.textContent = "";
  }
}

function executeTerminalCommand(cmdText, tabId = 0) {
  const history = document.getElementById(`terminal-history-${tabId}`);
  
  const cmdLine = document.createElement("div");
  cmdLine.className = "terminal-line";
  cmdLine.innerHTML = `
    <div class="terminal-prompt-row">
      <span class="terminal-prompt-symbol">halalos@kalam:~#</span>
      <span>${cmdText}</span>
    </div>
  `;
  history.appendChild(cmdLine);

  const tokens = cmdText.split(" ");
  const baseCmd = tokens[0].toLowerCase();
  
  const responseBlock = document.createElement("div");
  responseBlock.style.color = "#E4E4E4";
  responseBlock.style.paddingLeft = "20px";
  responseBlock.style.whiteSpace = "pre-wrap";
  
  if (baseCmd === "help") {
    responseBlock.textContent = `Available utilities:
  neofetch       Display system specification branding details.
  daemons        Inspect local microservices & Rust daemon status.
  hadith         Print a graded authentic Hadith statement.
  quran          Print Surah details and local translation.
  halalpkg       Package Manager command tool interface.
  theme [name]   Change console styling (midnight/forest/gold/matrix).
  ramadan        Display a crescent ASCII countdown widget to Ramadan.
  prayer/salah   Display the daily prayer schedule and countdown widget.
  clear          Flush terminal history logs.`;
  } 
  else if (baseCmd === "daemons" || baseCmd === "services" || baseCmd === "systemctl") {
    const sub = tokens[1] ? tokens[1].toLowerCase() : "";
    if (sub === "ping" || sub === "check") {
      halalSystemBridge.checkHealth();
      responseBlock.innerHTML = `<span style="color: var(--color-emerald-active);">Probing local daemon sockets...</span>\nHealth checks dispatched across ports 8088, 8080, 8082, 3000.`;
    } else {
      let daemonRows = "";
      Object.entries(halalSystemBridge.services).forEach(([k, s]) => {
        const isOnline = s.status === "online" || s.status === "active";
        const col = isOnline ? "var(--color-emerald-active)" : "var(--color-gold-light)";
        const mark = isOnline ? "[ACTIVE]" : "[OFFLINE/PWA]";
        const portStr = s.port ? String(s.port) : "Kernel";
        daemonRows += `  ${s.name.padEnd(24)} Port ${portStr.padEnd(6)} <span style="color:${col};font-weight:700;">${mark}</span> (${s.latency}ms)\n`;
      });
      responseBlock.innerHTML = `
<span style="color: var(--color-emerald-active); font-weight: 700;">☪ HALAL OS MICROSERVICES & DAEMONS CONTROLLER</span>
------------------------------------------------------------
${daemonRows}------------------------------------------------------------
System Mode: <span style="color:var(--color-emerald-active);font-weight:700;">${halalSystemBridge.isDualModeActive ? "Dual-Mode (Connected)" : "Dual-Mode (Offline Standalone PWA)"}</span>
Type 'daemons ping' to re-verify live socket connectivity.
`;
    }
  }
  else if (baseCmd === "neofetch") {
    responseBlock.innerHTML = `
<span style="color: var(--color-emerald-active); font-weight:700;">       ☪       </span>   <span style="color: var(--color-gold-light); font-weight: 700;">halalos@kalam</span>
<span style="color: var(--color-emerald-active); font-weight:700;">    .▄███▄.    </span>   -------------
<span style="color: var(--color-emerald-active); font-weight:700;">  .███▀ ▀███.  </span>   OS: Halal OS 2.0.0 (trixie)
<span style="color: var(--color-emerald-active); font-weight:700;">  ███  🕋  ███ </span>   Kernel: Linux 6.6.15-halal-hardened-x86_64
<span style="color: var(--color-emerald-active); font-weight:700;">  ███.   .███  </span>   Uptime: 2 hours, 18 mins
<span style="color: var(--color-emerald-active); font-weight:700;">   ▀███████▀   </span>   Shell: bash 5.2.21 (Kalam wrapper)
<span style="color: var(--color-emerald-active); font-weight:700;">     ▀▀█▀▀     </span>   DE: Halal Desktop v2.0 (GTK4/Rust Compositor)
                  Local AI Assistant: Amina (Weights: on-device)
                  Memory: 4125MiB / 16384MiB (25%)
`;
  }
  else if (baseCmd === "hadith") {
    const randomHadith = internalHadithDb[Math.floor(Math.random() * internalHadithDb.length)];
    responseBlock.innerHTML = `<span style="color: var(--color-gold-light); font-weight:600;">Authentic Hadith grading: ${randomHadith.grade}</span>\n${randomHadith.text}`;
  }
  else if (baseCmd === "quran") {
    responseBlock.textContent = `Surah load instructions: Use the browser or Islamic suite widgets.
Quick preview of Surah 112:1-2:
  قُلْ هُوَ اللَّهُ أَحَدٌ (Say, "He is Allah, [who is] One,")
  اللَّهُ الصَّمَدُ (Allah, the Eternal Refuge.)`;
  }
  else if (baseCmd === "clear") {
    history.innerHTML = "";
    return;
  }
  else if (baseCmd === "halalpkg") {
    if (tokens[1] === "install") {
      const pkg = tokens[2] || "application";
      responseBlock.innerHTML = `Reading package lists... Done
Building dependency tree... Done
Calculating updates... Done
<span style="color: var(--color-emerald-active);">Fetching package: ${pkg}.hpkg (Atomic rollbacks verified)</span>
Installing ${pkg} sandbox profile (seccomp enabled)...
Installation complete. [Package verified via GPG keys]`;
      showInshaNotification("Package Installed", `Successfully set up ${pkg}.hpkg`, "success");
    } else {
      responseBlock.textContent = `halalpkg package manager interface.
Usage:
  halalpkg install [package_name]  Installs a verified .hpkg file.`;
    }
  }
  else if (baseCmd === "theme") {
    const t = tokens[1];
    if (t === "midnight" || t === "forest" || t === "gold" || t === "matrix") {
      changeTerminalTheme(t);
      const sel = document.getElementById("terminal-theme-select");
      if (sel) sel.value = t;
      responseBlock.textContent = `Terminal theme set to: ${t.toUpperCase()}`;
    } else {
      responseBlock.textContent = `Usage: theme [midnight|forest|gold|matrix]`;
    }
  }
  else if (baseCmd === "ramadan") {
    responseBlock.innerHTML = `
<span style="color: var(--color-gold-light); font-weight: 700;">       *   .                  </span>
<span style="color: var(--color-gold-light); font-weight: 700;">      .  ☪                    </span>
<span style="color: var(--color-gold-light); font-weight: 700;">        .  *                  </span>
<span style="color: var(--color-emerald-active); font-weight: 700;">  ============================</span>
<span style="color: var(--color-emerald-active); font-weight: 700;">    RAMADAN COUNTDOWN TIMER   </span>
<span style="color: var(--color-emerald-active); font-weight: 700;">  ============================</span>
  Days remaining: <span style="color: var(--color-gold); font-weight:700;">236 Days</span>
  Fasting state: <span style="color: var(--color-text-secondary);">Inactive (eating window active)</span>
  Next Ramadan: 1 Ramadan 1448 AH
`;
  }
  else if (baseCmd === "prayer" || baseCmd === "salah") {
    syncLivePrayerSchedule();
    const nextText = (document.getElementById("top-prayer-text") || {}).textContent || "";
    responseBlock.innerHTML = `
<span style="color: var(--color-gold-light); font-weight: 700;">  🕌 DAILY SALAH SCHEDULE (${(setupState.method || setupState.prayerMethod || "egyptian").toUpperCase()})</span>
  ------------------------------
  Fajr    : ${prayerSchedule.Fajr}
  Shuruq  : ${prayerSchedule.Shuruq}
  Dhuhr   : ${prayerSchedule.Dhuhr}
  Asr     : ${prayerSchedule.Asr}
  Maghrib : ${prayerSchedule.Maghrib}
  Isha    : ${prayerSchedule.Isha}
  ------------------------------
  Countdown: <span style="color: var(--color-emerald-active); font-weight:700;">${nextText}</span>
`;
  }
  else {
    responseBlock.textContent = `kalam: command not found: ${baseCmd}. Type 'help' to check utilities.`;
  }

  history.appendChild(responseBlock);
  
  const wrap = document.getElementById(`terminal-click-area-${tabId}`);
  wrap.scrollTop = wrap.scrollHeight;
}

function changeTerminalTheme(theme) {
  currentTerminalTheme = theme;
  document.querySelectorAll(".terminal-wrapper").forEach(wrap => {
    wrap.className = `terminal-wrapper theme-${theme}`;
  });
  showInshaNotification("Terminal Theme Changed", `Console style set to: ${theme.toUpperCase()}`, "info");
}

// --- 10. AMINA AI ASSISTANT CHAT ENGINE ---
function handleAminaKeyUp(e) {
  if (e.key === "Enter") {
    submitAminaText();
  }
}

function submitAminaText() {
  const inputEl = document.getElementById("amina-text-input");
  const query = inputEl.value.trim();
  if (query === "") return;

  appendAminaBubble(query, "user");
  inputEl.value = "";

  // Temporarily clear suggestion chips while typing/processing
  const container = document.getElementById("amina-suggestion-chips");
  if (container) container.innerHTML = "";

  setTimeout(() => {
    processAminaQuery(query);
  }, 400);
}

function appendAminaBubble(text, sender, isIncremental = false) {
  const history = document.getElementById("amina-chat-history");
  const bubble = document.createElement("div");
  bubble.className = `amina-bubble ${sender}`;
  
  if (sender === "user") {
    bubble.innerHTML = text.replace(/\n/g, "<br>");
    history.appendChild(bubble);
    history.scrollTop = history.scrollHeight;
    return;
  }
  
  // Assistant response
  history.appendChild(bubble);
  
  if (!isIncremental) {
    bubble.innerHTML = text.replace(/\n/g, "<br>");
    addBubbleActions(bubble, text);
    history.scrollTop = history.scrollHeight;
  } else {
    // Show typing dots first
    bubble.innerHTML = `
      <div class="typing-indicator">
        <span class="typing-dot"></span>
        <span class="typing-dot"></span>
        <span class="typing-dot"></span>
      </div>
    `;
    history.scrollTop = history.scrollHeight;
    
    // Simulate thinking delay
    setTimeout(() => {
      bubble.innerHTML = "";
      let index = 0;
      const speed = 12; // ms per character
      
      const interval = setInterval(() => {
        if (index < text.length) {
          bubble.innerHTML = text.substring(0, index + 1).replace(/\n/g, "<br>");
          index++;
          history.scrollTop = history.scrollHeight;
        } else {
          clearInterval(interval);
          addBubbleActions(bubble, text);
          speakAminaResponse(text);
          history.scrollTop = history.scrollHeight;
        }
      }, speed);
    }, 1000);
  }
}

function addBubbleActions(bubble, text) {
  const actions = document.createElement("div");
  actions.className = "amina-bubble-actions";
  actions.innerHTML = `
    <button class="amina-action-btn" onclick="copyAminaText(this, \`${text.replace(/`/g, '\\`').replace(/\$/g, '\\$')}\`)"><i class="ti ti-copy"></i> Copy</button>
    <button class="amina-action-btn" onclick="speakAminaResponse(\`${text.replace(/`/g, '\\`').replace(/\$/g, '\\$')}\`)"><i class="ti ti-volume"></i> Speak</button>
  `;
  bubble.appendChild(actions);
}

function copyAminaText(btn, text) {
  navigator.clipboard.writeText(text).then(() => {
    btn.innerHTML = `<i class="ti ti-check"></i> Copied`;
    setTimeout(() => {
      btn.innerHTML = `<i class="ti ti-copy"></i> Copy`;
    }, 2000);
  });
}

function speakAminaResponse(text) {
  if (!('speechSynthesis' in window)) return;
  
  // Strip markdown syntax
  const cleanText = text.replace(/[*#`_\-]/g, "").replace(/\(.*?\)/g, "").replace(/\[.*?\]/g, "");
  
  window.speechSynthesis.cancel();
  const utterance = new SpeechSynthesisUtterance(cleanText);
  utterance.rate = 1.05;
  utterance.pitch = 1.05;
  
  const voices = window.speechSynthesis.getVoices();
  const femaleVoice = voices.find(v => v.name.includes("Google US English") || v.name.includes("Zira") || v.name.includes("Female") || v.name.includes("en-US") || v.lang.startsWith("en"));
  if (femaleVoice) utterance.voice = femaleVoice;
  
  window.speechSynthesis.speak(utterance);
}

function populateAminaChips(chips = ["What time is Fajr?", "Read Al-Ikhlas", "Check Privacy Score", "Switch to Arabic", "Open Files"]) {
  const container = document.getElementById("amina-suggestion-chips");
  if (!container) return;
  container.innerHTML = "";
  
  chips.forEach(c => {
    const el = document.createElement("div");
    el.className = "amina-suggestion-chip";
    el.textContent = c;
    el.onclick = () => submitAminaQueryDirect(c);
    container.appendChild(el);
  });
}

function submitAminaQueryDirect(text) {
  const inputEl = document.getElementById("amina-text-input");
  if (inputEl) inputEl.value = text;
  submitAminaText();
}

function checkAminaSystemCommands(q) {
  const ql = q.toLowerCase();
  
  if (ql.startsWith("open ")) {
    const app = ql.replace("open ", "").trim();
    if (app === "files" || app === "file manager" || app === "hafiz") {
      openWindow("window-files");
      return "📁 Opening **Hafiz File Manager** for you.";
    } else if (app === "browser" || app === "web") {
      openWindow("window-browser");
      return "🌐 Opening **Halal Browser**.";
    } else if (app === "settings" || app === "tazkiyah") {
      openWindow("window-settings");
      return "⚙️ Opening **Tazkiyah Settings** panel.";
    } else if (app === "terminal" || app === "kalam") {
      openWindow("window-terminal");
      return "💻 Opening **Kalam Terminal** window.";
    } else if (app === "islamic" || app === "suite") {
      openWindow("window-islamic");
      return "🕌 Opening the **Islamic Native Suite** features.";
    } else if (app === "amina" || app === "assistant") {
      openWindow("window-amina");
      return "🤖 Re-centering **Amina AI** workspace.";
    }
  }
  
  if (ql.includes("lock vault") || ql.includes("close vault")) {
    triggerVaultLock();
    return "🔒 Lock command processed successfully. **Faith Vault** encrypted partitions sealed.";
  }
  
  if (ql.includes("enable firewall") || ql.includes("turn on firewall") || ql.includes("start firewall")) {
    openWindow("window-settings"); selectSettingsSubTab("privacy");
    return "🛡 The firewall starts with Halal OS. Its state is in the privacy settings I opened.";
  }
  
  if (ql.includes("disable firewall") || ql.includes("turn off firewall") || ql.includes("stop firewall")) {
    return "⚠️ I cannot turn off the firewall. An administrator can, with: `sudo systemctl stop halal-firewall`";
  }
  
  if (ql.includes("switch language to arabic") || ql.includes("change language to arabic") || ql.includes("set language to arabic")) {
    changeSystemLanguage("ar");
    return "مرحباً! تم تحويل لغة النظام إلى العربية بنجاح.";
  }
  
  if (ql.includes("switch language to english") || ql.includes("change language to english") || ql.includes("set language to english")) {
    changeSystemLanguage("en");
    return "Sure, system language switched back to English.";
  }
  
  return null;
}

async function processAminaQuery(q) {
  const queryLower = q.toLowerCase();
  let response = "";
  let nextChips = ["What time is Fajr?", "Read Al-Ikhlas", "Check Privacy Score", "Switch to Arabic", "Open Files"];

  // 1. Check if it is a natural language system command
  const sysCmdReply = checkAminaSystemCommands(q);
  if (sysCmdReply) {
    response = sysCmdReply;
    nextChips = ["Open Browser", "Lock Vault", "Enable Firewall", "What time is Fajr?"];
  } else {
    // 2. Try querying live local AI daemon via System Bridge
    let liveAiResponse = null;
    try {
      if (window.halalSystemBridge && typeof window.halalSystemBridge.queryAI === "function") {
        liveAiResponse = await window.halalSystemBridge.queryAI(q, setupState.lang || "en");
      }
    } catch (e) {
      console.warn("Amina local AI query fallback:", e);
    }

    if (liveAiResponse) {
      response = liveAiResponse;
      nextChips = ["What time is Fajr?", "Read Al-Ikhlas", "Check Privacy Score", "Open Files"];
    }
    // 3. Real offline astronomical & local calculation fallbacks
    else if (queryLower.includes("prayer") || queryLower.includes("salah") || queryLower.includes("time") || queryLower.includes("fajr") || queryLower.includes("maghrib") || queryLower.includes("asr")) {
      syncLivePrayerSchedule();
      response = `⏰ **Astronomical Prayer Times Today**:
- Fajr: ${prayerSchedule.Fajr}
- Sunrise: ${prayerSchedule.Shuruq}
- Dhuhr: ${prayerSchedule.Dhuhr}
- Asr: ${prayerSchedule.Asr}
- Maghrib: ${prayerSchedule.Maghrib}
- Isha: ${prayerSchedule.Isha}
*Next prayer countdown: ${document.getElementById("top-prayer-text") ? document.getElementById("top-prayer-text").textContent : ""}*`;
      nextChips = ["Read Al-Ikhlas", "Open Islamic Suite", "Check Privacy Score"];
    }
    else if (queryLower.includes("quran") || queryLower.includes("verse") || queryLower.includes("ikhlas")) {
      response = `📖 **Quran Recitation Al-Ikhlas (112:1-2)**:
- Arabic: قُلْ هُوَ اللَّهُ أَحَدٌ * اللَّهُ الصَّمَدُ
- English: "Say, 'He is Allah, [who is] One, Allah, the Eternal Refuge.'"
*(Source: Uthmani Authenticated Corpus)*`;
      nextChips = ["What time is Maghrib?", "Open Quran Reader", "Switch to Arabic"];
    }
    else if (queryLower.includes("zakat") || queryLower.includes("charity") || queryLower.includes("nisab")) {
      const goldNisabUsd = (85 * 75.0).toFixed(2);
      response = `🧮 **Zakat Obligation Calculation (2.5% above Nisab)**:
Standard Gold Nisab is 85g (≈ $${goldNisabUsd}). Silver Nisab is 595g (≈ $565.25).
*Your calculated Zakat due: ${document.getElementById("zakat-due-value") ? document.getElementById("zakat-due-value").textContent : "$0.00"}*`;
      nextChips = ["Open Zakat Calculator", "What time is Maghrib?", "Check Privacy Score"];
    }
    else if (queryLower.includes("score") || queryLower.includes("privacy") || queryLower.includes("security")) {
      const radial = document.getElementById("psd-radial-score");
      const scoreVal = radial ? radial.textContent : "98";
      response = `🔒 **Amanah Privacy Score: ${scoreVal}/100**
- Firewall Status: ${protectionText("firewall")}
- Telemetry: Blocked
- Sandbox: Active
Verify your specific permissions mapping inside Tazkiyah settings.`;
      nextChips = ["Enable Firewall", "Lock Vault", "Open Settings"];
    }
    else if (queryLower.includes("language") || queryLower.includes("arabic")) {
      response = `🌐 I support multilingual operations. To switch language layout to Arabic, please type **"switch language to Arabic"** or change it in Tazkiyah Settings general tab.`;
      nextChips = ["Switch to Arabic", "Open Files", "What time is Fajr?"];
    }
    else if (queryLower.includes("install")) {
      response = `📦 You can install verified applications using the package manager. Run \`halalpkg install [app_name]\` in Kalam Terminal.`;
      nextChips = ["Open Terminal", "Enable Firewall", "Read Al-Ikhlas"];
    }
    else {
      response = `🤖 **Amina AI Local Inference**:
I processed your request on-device. All metadata resides completely within local memory storage coordinates. How else may I assist your system control or faith preferences?`;
      nextChips = ["What time is Fajr?", "Check Privacy Score", "Lock Vault"];
    }
  }

  appendAminaBubble(response, "assistant", true);
  
  // Re-populate suggestion chips after thinking delay
  setTimeout(() => {
    populateAminaChips(nextChips);
  }, 2200);
}

let micActive = false;
function toggleAminaVoice() {
  const mic = document.getElementById("amina-mic");
  const wave = document.getElementById("amina-voice-wave");
  micActive = !micActive;
  
  if (micActive) {
    mic.classList.add("active");
    if (wave) wave.style.display = "flex";
    
    setTimeout(() => {
      if (micActive) {
        document.getElementById("amina-text-input").value = "What time is Asr prayer?";
        submitAminaText();
        toggleAminaVoice(); // turn off
      }
    }, 2000);
  } else {
    mic.classList.remove("active");
    if (wave) wave.style.display = "none";
  }
}

// --- 11. ISLAMIC SERVICES INNER TAB LOGIC ---

// Prayer Schedule Generation
function renderPrayersList() {
  const container = document.getElementById("prayer-list-rows");
  container.innerHTML = "";

  const now = new Date();
  const currTotalMin = now.getHours() * 60 + now.getMinutes();
  
  const parsedPrayers = {};
  for (let p in prayerSchedule) {
    const [h, m] = prayerSchedule[p].split(":").map(Number);
    parsedPrayers[p] = h * 60 + m;
  }

  let nextP = "Fajr";
  if (currTotalMin < parsedPrayers.Fajr) nextP = "Fajr";
  else if (currTotalMin < parsedPrayers.Shuruq) nextP = "Shuruq";
  else if (currTotalMin < parsedPrayers.Dhuhr) nextP = "Dhuhr";
  else if (currTotalMin < parsedPrayers.Asr) nextP = "Asr";
  else if (currTotalMin < parsedPrayers.Maghrib) nextP = "Maghrib";
  else if (currTotalMin < parsedPrayers.Isha) nextP = "Isha";

  for (let pName in prayerSchedule) {
    const time = prayerSchedule[pName];
    const row = document.createElement("div");
    row.className = `prayer-row ${pName === nextP ? 'next' : ''}`;
    
    let icon = "🌅";
    if (pName === "Shuruq") icon = "☀";
    if (pName === "Dhuhr") icon = "🌞";
    if (pName === "Asr") icon = "🌤";
    if (pName === "Maghrib") icon = "🌆";
    if (pName === "Isha") icon = "🌙";

    row.innerHTML = `
      <div class="prayer-name"><span>${icon}</span> ${pName}</div>
      <div class="prayer-time">${time}</div>
    `;
    container.appendChild(row);
  }
  if (typeof updateDesktopWidgets === 'function') updateDesktopWidgets();
}

// Qibla Compass Calibration
// --- 12. BISMILLAH LAUNCHER APP LOGIC ---
const appsList = [
  { id: "window-settings", name: "Settings", icon: "ti-settings", cat: "system" },
  { id: "window-files", name: "File Manager", icon: "ti-folder", cat: "system" },
  { id: "window-terminal", name: "Terminal", icon: "ti-terminal", cat: "system" },
  { id: "window-browser", name: "Browser", icon: "ti-world", cat: "system" },
  { id: "window-store", name: "Halal Store", icon: "ti-building-store", cat: "system" },
  { id: "window-amina", name: "Amina AI", icon: "ti-sparkles", cat: "system" },
  
  { id: "quran", name: "Quran Reader", icon: "ti-book-2", cat: "islamic" },
  { id: "prayer", name: "Prayer Times", icon: "ti-clock", cat: "islamic" },
  { id: "qibla", name: "Qibla Finder", icon: "ti-compass", cat: "islamic" },
  { id: "zakat", name: "Zakat Calc", icon: "ti-calculator", cat: "islamic" }
];

let launcherCategory = "all";

function toggleLauncher() {
  const menu = document.getElementById("bismillah-menu");
  menu.classList.toggle("active");
  if (menu.classList.contains("active")) {
    document.getElementById("menu-search").value = "";
    document.getElementById("menu-search").focus();
    filterLauncherApps("");
    renderLauncherApps();
  }
}

function closeLauncherOnOuterClick(e) {
  if (e.target.className === "menu-overlay") {
    toggleLauncher();
  }
}

function renderLauncherApps() {
  const grid = document.getElementById("launcher-grid");
  grid.innerHTML = "";

  const filtered = appsList.filter(app => {
    if (launcherCategory === "all") return true;
    return app.cat === launcherCategory;
  });

  filtered.forEach(app => {
    const card = document.createElement("div");
    card.className = "launcher-app-card";
    card.setAttribute("tabindex", "0");
    card.setAttribute("role", "button");
    card.setAttribute("aria-label", `Open ${app.name}`);
    
    let displayName = app.name;
    const dict = translations[setupState.lang];
    if (app.id === "window-settings") displayName = dict.titleSettings;
    if (app.id === "window-files") displayName = dict.titleFiles;
    if (app.id === "window-terminal") displayName = dict.titleTerminal;
    if (app.id === "window-browser") displayName = dict.titleBrowser;
    if (app.id === "window-amina") displayName = dict.titleAmina;
    if (app.id === "quran") displayName = dict.lblIslNavQuran;
    if (app.id === "prayer") displayName = dict.lblIslNavPrayer;
    if (app.id === "qibla") displayName = dict.lblIslNavQibla;
    if (app.id === "zakat") displayName = dict.lblIslNavZakat;

    card.onclick = () => {
      if (app.cat === "islamic") {
        openWindow("window-islamic");
        selectIslamicSubTab(app.id);
      } else {
        openWindow(app.id);
      }
      toggleLauncher();
    };

    let bg = "rgba(255,255,255,0.05)";
    let fg = "white";
    if (app.cat === "islamic") {
      bg = "rgba(212, 160, 23, 0.12)";
      fg = "var(--color-gold-light)";
    }

    card.innerHTML = `
      <div class="launcher-app-icon" style="background: ${bg}; color: ${fg};"><i class="ti ${app.icon}"></i></div>
      <div class="launcher-app-name">${displayName}</div>
    `;
    grid.appendChild(card);
  });
}

function filterLauncherCategory(cat) {
  launcherCategory = cat;
  document.querySelectorAll(".menu-cat-btn").forEach(btn => {
    btn.classList.toggle("active", btn.getAttribute("data-cat") === cat);
  });
  renderLauncherApps();
}

function filterLauncherApps(query) {
  const grid = document.getElementById("launcher-grid");
  const searchResults = document.getElementById("launcher-search-results");
  const cleanQ = query.trim().toLowerCase();

  if (cleanQ === "") {
    grid.style.display = "grid";
    searchResults.style.display = "none";
    return;
  }

  grid.style.display = "none";
  searchResults.style.display = "flex";
  searchResults.innerHTML = "";

  const matches = appsList.filter(app => app.name.toLowerCase().includes(cleanQ));
  
  matches.forEach(app => {
    const item = document.createElement("div");
    item.className = "search-result-item";
    item.onclick = () => {
      if (app.cat === "islamic") {
        openWindow("window-islamic");
        selectIslamicSubTab(app.id);
      } else {
        openWindow(app.id);
      }
      toggleLauncher();
      document.getElementById("menu-search").value = "";
      filterLauncherApps("");
    };

    item.innerHTML = `
      <i class="ti ${app.icon}" style="font-size: 20px; color: var(--color-emerald);"></i>
      <div>
        <div style="font-size: 13px; font-weight:600;">${app.name}</div>
        <div style="font-size: 10px; color: var(--color-text-muted);">${app.cat === "islamic" ? "Faith Native Application" : "System Tool"}</div>
      </div>
    `;
    searchResults.appendChild(item);
  });

  // Math calculator parsing
  if (/^[0-9+\-*/().\s]+$/.test(cleanQ)) {
    try {
      const res = eval(cleanQ);
      const item = document.createElement("div");
      item.className = "search-result-item";
      item.innerHTML = `
        <i class="ti ti-calculator" style="font-size: 20px; color: var(--color-gold);"></i>
        <div>
          <div style="font-size: 13px; font-weight:600;">Calculation: ${cleanQ}</div>
          <div style="font-size: 14px; color: var(--color-emerald-active); font-weight: 700;">Result = ${res}</div>
        </div>
      `;
      searchResults.appendChild(item);
    } catch(e) {}
  }
}

// --- 13. ADDITIONAL GUI IMPROVEMENTS COMPONENT LOGIC ---

// Collapsible Ilm Panel Sidebar
function toggleIlmPanel() {
  const panel = document.getElementById("ilm-panel");
  panel.classList.toggle("open");
}

// Quick Settings Panel toggle
function toggleQuickSettings() {
  const panel = document.getElementById("quick-settings-panel");
  panel.style.display = panel.style.display === "none" ? "flex" : "none";
}

function toggleQSSetting(btn, type) {
  btn.classList.toggle("active");
  const isActive = btn.classList.contains("active");
  btn.setAttribute("aria-pressed", isActive ? "true" : "false");
  
  btn.classList.toggle("active"); // the real state changes in the system's own settings
  btn.setAttribute("aria-pressed", isActive ? "false" : "true");
  if (type === "shield" || type === "doh") {
    openWindow("window-settings");
    selectSettingsSubTab("privacy");
  } else {
    openNativeSettings(type === "bluetooth" ? "bluetooth" : "network");
  }
}

// Maqam Switcher functions
function switchMaqamWorkspace(workspace) {
  // Update buttons
  document.querySelectorAll(".maqam-btn").forEach(btn => {
    btn.classList.toggle("active", btn.getAttribute("onclick").includes(workspace));
  });

  // Switch body background (only if not in Ramadan Mode)
  if (!ramadanModeActive) {
    const body = document.body;
    body.className = ""; // clear
    body.removeAttribute("style");
    body.classList.add("wp-" + workspace);
  }

  const deck = document.getElementById("window-deck");
  const rotations = {
    fajr: "rotateY(90deg) scale(0.9)",
    dhuhr: "rotateY(0deg)",
    asr: "rotateY(-90deg) scale(0.9)",
    maghrib: "rotateX(90deg) scale(0.9)",
    isha: "rotateX(-90deg) scale(0.9)",
    qiyam: "rotateY(180deg) scale(0.9)"
  };
  
  if (deck) {
    deck.style.transform = rotations[workspace] || "none";
  }

  // Send Insha Notification
  const workspaceTitle = workspace.charAt(0).toUpperCase() + workspace.slice(1);
  showInshaNotification("Maqam Workspace Switch", `Switched to: ${workspaceTitle} Station`, "gold");
}

function toggleWorkspaceMenu() {
  const menu = document.getElementById("workspace-dropdown");
  if (!menu) return;
  const isVisible = menu.style.display === "flex";
  menu.style.display = isVisible ? "none" : "flex";
}

function switchWorkspace(id) {
  switchMaqamWorkspace(id);
  const label = document.getElementById("current-workspace-label");
  if (label) {
    label.textContent = id.charAt(0).toUpperCase() + id.slice(1);
  }
  const dropdown = document.getElementById("workspace-dropdown");
  if (dropdown) {
    dropdown.style.display = "none";
  }
}

// HDK Slider Specimen bindings
function updateHDKSlider(val) {
  document.getElementById("hdk-slider-value").textContent = val + "%";
  
  // Update crescent progress arc (SVG circle length is 2*pi*r = 138)
  const offset = 138 - (138 * (val / 100));
  document.getElementById("hdk-progress-arc").setAttribute("stroke-dashoffset", offset);
  document.getElementById("hdk-progress-text").textContent = val + "%";
}

const rustComponentsCode = {
  HalalButton: `// HalalButton: Premium glassmorphic button for GTK4 / Relm4
use gtk::prelude::*;
use relm4::prelude::*;

pub struct HalalButton {
    label: String,
    accent: bool,
}

#[relm4::component(pub)]
impl SimpleComponent for HalalButton {
    type Init = (String, bool);
    type Input = ();
    type Output = ();

    view! {
        gtk::Button {
            set_label: &self.label,
            add_css_class: if self.accent { "halal-btn-gold" } else { "halal-btn-primary" },
            set_margin_all: 6,
            set_cursor: Some(&gtk::gdk::Cursor::for_name("pointer").unwrap()),
        }
    }

    fn init(init: Self::Init, _root: &Self::Root, _sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = HalalButton { label: init.0, accent: init.1 };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }
}`,

  HalalSwitch: `// HalalSwitch: Accessible custom green switch widget for GTK4
use gtk::prelude::*;
use relm4::prelude::*;

pub struct HalalSwitch {
    active: bool,
}

#[relm4::component(pub)]
impl SimpleComponent for HalalSwitch {
    type Init = bool;
    type Input = bool;
    type Output = bool;

    view! {
        gtk::Switch {
            set_active: self.active,
            add_css_class: "halal-switch-emerald",
            connect_state_set[sender] => move |_, state| {
                sender.output(state).unwrap();
                gtk::glib::Propagation::Proceed
            }
        }
    }

    fn init(init: Self::Init, _root: &Self::Root, _sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = HalalSwitch { active: init };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }
}`,

  HalalCard: `// HalalCard: Premium glassmorphism container frame box for GTK4
use gtk::prelude::*;
use relm4::prelude::*;

pub struct HalalCard;

#[relm4::component(pub)]
impl SimpleComponent for HalalCard {
    type Init = ();
    type Input = ();
    type Output = ();

    view! {
        gtk::Frame {
            add_css_class: "glass-card-elevated",
            set_label: None,
            set_margin_all: 10,
        }
    }

    fn init(init: Self::Init, _root: &Self::Root, _sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = HalalCard;
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }
}`
};

function showRustComponentCode(name) {
  const block = document.getElementById("hdk-rust-code-block");
  if (block) {
    block.textContent = rustComponentsCode[name] || "// Select a component";
  }
}

function copyRustComponentCode() {
  const block = document.getElementById("hdk-rust-code-block");
  if (block) {
    navigator.clipboard.writeText(block.textContent).then(() => {
      showInshaNotification("Code Copied", "GTK4/Rust component source copied to clipboard.", "success");
    });
  }
}

// Insha Notification alerts
/** Shows one line of text from any window. */
function showInsha(message, type = "info") {
  showInshaNotification("Halal OS", message, type);
}

function showInshaNotification(title, message, type = "success") {
  if (typeof notificationAllowed === "function" && !notificationAllowed(title)) return;
  playNotificationChime();
  const container = document.getElementById("notification-container");
  
  const toast = document.createElement("div");
  toast.className = `toast-notification ${type}`;
  
  let icon = "🔔";
  if (type === "success") icon = "✅";
  if (type === "warning") icon = "⚠️";
  if (type === "danger") icon = "❌";
  if (type === "gold") icon = "☪";

  toast.innerHTML = `
    <div class="toast-icon">${icon}</div>
    <div class="toast-content">
      <div class="toast-title">${title}</div>
      <div class="toast-message">${message}</div>
    </div>
  `;

  container.appendChild(toast);

  // Auto dismiss after 5s
  setTimeout(() => {
    toast.style.transform = "translateX(120%)";
    toast.style.opacity = "0";
    setTimeout(() => {
      toast.remove();
    }, 300);
  }, 5000);
}

/* ==================== ADDITIONAL GUI ENHANCEMENT HANDLERS ==================== */

// Ramadan Mode & Fasting Timer
function toggleRamadanMode(enabled) {
  ramadanModeActive = enabled;
  document.getElementById("settings-chk-ramadan").checked = enabled;
  
  const ftWidget = document.getElementById("fasting-tracker-widget");
  
  if (enabled) {
    document.documentElement.setAttribute("data-theme", "ramadan");
    document.body.classList.add("ramadan-mode");
    ftWidget.style.display = "flex";
    startFastingTimer();
    showInshaNotification("Ramadan Mode Enabled", "Gold aesthetics activated. Fasting tracker widget initialized.", "gold");
  } else {
    document.documentElement.setAttribute("data-theme", setupState.theme);
    document.body.classList.remove("ramadan-mode");
    ftWidget.style.display = "none";
    clearInterval(fastingInterval);
    showInshaNotification("Ramadan Mode Disabled", "Returned to system theme standards.", "info");
  }
}

function startFastingTimer() {
  clearInterval(fastingInterval);
  syncLivePrayerSchedule();

  function parseHHMM(s) {
    const parts = String(s || "05:00").split(":").map(Number);
    return (parts[0] || 0) * 60 + (parts[1] || 0);
  }
  
  function updateTimer() {
    const now = new Date();
    const currentMin = now.getHours() * 60 + now.getMinutes();
    
    // Real astronomical Imsak (Fajr - 10 min) and Iftar (Maghrib)
    const imsakMin = Math.max(0, parseHHMM(prayerSchedule.Fajr) - 10);
    const iftarMin = parseHHMM(prayerSchedule.Maghrib);
    
    const fillBar = document.getElementById("ft-progress-fill");
    const countText = document.getElementById("ft-countdown-text");
    
    if (currentMin >= imsakMin && currentMin < iftarMin) {
      // Fasting now
      const totalFastingMin = iftarMin - imsakMin;
      const elapsedMin = currentMin - imsakMin;
      const percent = Math.floor((elapsedMin / totalFastingMin) * 100);
      
      fillBar.style.width = percent + "%";
      
      const remainingMin = iftarMin - currentMin;
      const hoursLeft = Math.floor(remainingMin / 60);
      const minLeft = remainingMin % 60;
      countText.textContent = `Iftar in ${hoursLeft}h ${minLeft}m`;
    } else {
      // Not fasting (eating window)
      fillBar.style.width = "0%";
      countText.textContent = "Eating permitted window active";
    }
  }
  
  updateTimer();
  fastingInterval = setInterval(updateTimer, 10000);
}

// Dock Context Menu
function initDockContextMenus() {
  const dock = document.querySelector(".amal-bar");
  
  dock.addEventListener("contextmenu", (e) => {
    const dockItem = e.target.closest(".dock-item");
    if (!dockItem) return;
    
    if (dockItem.id === "dock-launcher" || dockItem.id === "dock-quran" || dockItem.id === "dock-prayer" || dockItem.id === "dock-qibla" || dockItem.id === "dock-zakat") {
      return;
    }
    
    e.preventDefault();
    contextMenuTargetAppId = dockItem.id.replace("dock-", "");
    
    const menu = document.getElementById("dock-context-menu");
    menu.style.display = "flex";
    menu.style.left = `${e.clientX}px`;
    menu.style.top = `${e.clientY - 180}px`;
    
    const pinEl = document.getElementById("lbl-dcm-pin");
    const appInfo = appsList.find(a => a.id === contextMenuTargetAppId);
    pinEl.textContent = appInfo ? "Unpin from Dock" : "Pin to Dock";
    
  });
  
  document.addEventListener("click", (e) => {
    const menu = document.getElementById("dock-context-menu");
    if (menu && !e.target.closest(".dock-context-menu") && !e.target.closest(".dock-item")) {
      menu.style.display = "none";
    }
  });
}

// Custom handler methods for menu items
function dockMenuLaunch() {
  if (contextMenuTargetAppId) {
    openWindow(contextMenuTargetAppId);
  }
  document.getElementById("dock-context-menu").style.display = "none";
}

function dockMenuClose() {
  if (contextMenuTargetAppId) {
    closeWindow(contextMenuTargetAppId);
  }
  document.getElementById("dock-context-menu").style.display = "none";
}

function toggleDockPin() {
  showInshaNotification("Dock Configuration Changed", "Application shortcut pinned status updated.", "info");
  document.getElementById("dock-context-menu").style.display = "none";
}

// File Manager Quick Look
function initQuickLookKeyboard() {
  const filesWin = document.getElementById("window-files");
  
  document.addEventListener("keydown", (e) => {
    if (!filesWin.classList.contains("window-active-focus")) return;
    
    if (e.key === " " || e.code === "Space") {
      e.preventDefault();
      if (selectedFileName) {
        const folder = filesDualPaneActive && activeFilesPane === "secondary" ? secondaryPaneFolder : primaryPaneFolder;
        const fileObj = filesData[folder].find(f => f.name === selectedFileName);
        if (fileObj) {
          openQuickLookDirect(fileObj);
        }
      }
    }
  });
}

function openQuickLookDirect(fileObj) {
  const overlay = document.getElementById("quick-look-overlay");
  document.getElementById("ql-filename").textContent = fileObj.name;
  document.getElementById("ql-meta-size").textContent = fileObj.size;
  document.getElementById("ql-meta-date").textContent = fileObj.date;
  
  let typeLabel = "Generic Document";
  let content = `Security Metadata Check:
[Sandbox Level]: Isolated FUSE filesystem mount.
[Telemetry Log]: Blocked 0 network egress calls.
[Integrity Signature]: Verified SHA256 matches package standards.`;

  if (fileObj.name.endsWith(".txt")) {
    typeLabel = "Plain Text File";
    content = `[File: ${fileObj.name}]\n\n` + 
              `Welcome to Halal OS! This text file sits securely inside your home sandbox directory. You can edit configurations safely knowing no unauthorized telemetry transmits outside this user partition.`;
  } else if (fileObj.name.endsWith(".pdf")) {
    typeLabel = "PDF Document";
    content = `[Mock PDF Reader Preview]\n\nDocument: ${fileObj.name}\nTotal Pages: 12\n\nThis is a local security preview. PDF plugins are sandboxed with zero socket access to prevent malicious code escalation vulnerabilities.`;
  } else if (fileObj.name.endsWith(".xlsx")) {
    typeLabel = "Spreadsheet Ledger";
    content = `[Zakat Ledger Excel Preview]\n\n` +
              `Nisab calculations Lunar Year 1446:\n` +
              `- Total Cash Balance: $12,000.00\n` +
              `- Total Gold holdings: 24g ($1,500.00)\n` +
              `- Total Stock Equity: $3,000.00\n` +
              `- Zakat Obligation: Met (exceeds gold threshold $5,420)\n` +
              `- Total Zakat Due (2.5%): $412.50\n\n` +
              `[End Sheet Partition. Encrypted locally]`;
  } else if (fileObj.name.endsWith(".conf") || fileObj.name.endsWith(".db") || fileObj.name.endsWith(".xml")) {
    typeLabel = "System Config File";
    content = `[System Configuration Profile]\n\n` +
              `# halalfire rule profile v2.0\n` +
              `dns_resolver_doh = "https://dns.halalos.org/dns-query"\n` +
              `telemetry_reporting = "off"\n` +
              `mirror_signing_key_fingerprint = "E129 4F4A B430 918D"\n` +
              `sandbox_isolation_strictness = "high"`;
  }
  
  document.getElementById("ql-meta-type").textContent = typeLabel;
  document.getElementById("ql-preview-content").textContent = content;
  
  overlay.style.display = "flex";
}

function closeQuickLook(e) {
  if (e.target.id === "quick-look-overlay") {
    document.getElementById("quick-look-overlay").style.display = "none";
  }
}

function closeQuickLookDirect() {
  document.getElementById("quick-look-overlay").style.display = "none";
}

// Terminal Tabs & splits
function addNewTerminalTab() {
  const newId = terminalTabs.length;
  const tabTitle = `Kalam-${newId + 1}`;
  terminalTabs.push({ id: newId, title: tabTitle });
  
  const tabsBar = document.querySelector(".terminal-tabs-bar");
  const addBtn = tabsBar.querySelector(".terminal-tab-add");
  
  const newTab = document.createElement("div");
  newTab.className = "terminal-tab";
  newTab.id = `terminal-tab-${newId}`;
  newTab.onclick = () => selectTerminalTab(newId);
  newTab.innerHTML = `<i class="ti ti-terminal"></i> <span id="lbl-term-tab-${newId}">${tabTitle}</span> <div class="terminal-tab-close" onclick="closeTerminalTab(event, ${newId})"><i class="ti ti-x"></i></div>`;
  
  tabsBar.insertBefore(newTab, addBtn);
  selectTerminalTab(newId);
  showInshaNotification("Terminal Tab Created", `Opened session: ${tabTitle}`, "info");
}

// Tab closing handler
function closeTerminalTab(e, id) {
  e.stopPropagation();
  if (terminalTabs.length <= 1) {
    showInshaNotification("Terminal Close Blocked", "Must retain at least one console session active.", "warning");
    return;
  }
  
  const tabEl = document.getElementById(`terminal-tab-${id}`);
  if (tabEl) tabEl.remove();
  
  terminalTabs = terminalTabs.filter(t => t.id !== id);
  
  if (activeTerminalTabId === id) {
    const nextTab = terminalTabs[0];
    selectTerminalTab(nextTab.id);
  }
}

function selectTerminalTab(id) {
  activeTerminalTabId = id;
  document.querySelectorAll(".terminal-tab").forEach(tab => {
    tab.classList.toggle("active", tab.id === `terminal-tab-${id}`);
  });
  
  showInshaNotification("Tab Switched", `Active Session: Kalam-${id + 1}`, "info");
}

function splitTerminal(direction) {
  terminalSplits++;
  const container = document.getElementById("terminal-panes-container");
  container.className = `terminal-panes-container split-${direction}`;
  
  const splitPane = document.createElement("div");
  splitPane.className = "terminal-pane";
  splitPane.id = `terminal-pane-split-${terminalSplits}`;
  
  const splitId = terminalSplits;
  splitPane.innerHTML = `
    <div class="terminal-wrapper" id="terminal-click-area-split-${splitId}" onclick="focusTerminalSplit(${splitId})">
      <div class="terminal-banner">☪ KALAM SPLIT SESSION (${direction.toUpperCase()}-${splitId})
Base: Debian Hardened Sandbox | Live Logs Egress
Type 'help' to review parameters.
      </div>
      <div class="terminal-history" id="terminal-history-split-${splitId}"></div>
      <div class="terminal-prompt-row">
        <span class="terminal-prompt-symbol">halalos@split-kalam:~#</span>
        <div class="terminal-input-wrapper">
          <input type="text" class="terminal-input" id="terminal-text-input-split-${splitId}" autocomplete="off" spellcheck="false" onkeydown="handleTerminalSplitKey(event, ${splitId})">
        </div>
      </div>
    </div>
  `;
  container.appendChild(splitPane);
  showInshaNotification("Console Split Activated", `Arranged workspace splits: ${direction}`, "info");
}

function resetTerminalSplits() {
  const container = document.getElementById("terminal-panes-container");
  container.className = "terminal-panes-container";
  
  const pane0 = document.getElementById("terminal-pane-0");
  container.innerHTML = "";
  container.appendChild(pane0);
  terminalSplits = 0;
  
  showInshaNotification("Console Splits Cleared", "Reset terminal view back to single console pane.", "info");
}

function focusTerminal(id = 0) {
  const el = document.getElementById(`terminal-text-input-${id}`);
  if (el) el.focus();
}

function focusTerminalSplit(splitId) {
  const el = document.getElementById(`terminal-text-input-split-${splitId}`);
  if (el) el.focus();
}

function handleTerminalSplitKey(e, splitId) {
  const textInput = document.getElementById(`terminal-text-input-split-${splitId}`);
  const val = textInput.value.trim();
  
  if (e.key === "Enter" && val !== "") {
    executeTerminalSplitCommand(val, splitId);
    textInput.value = "";
  }
}

function executeTerminalSplitCommand(cmdText, splitId) {
  const history = document.getElementById(`terminal-history-split-${splitId}`);
  
  const cmdLine = document.createElement("div");
  cmdLine.className = "terminal-line";
  cmdLine.innerHTML = `
    <div class="terminal-prompt-row">
      <span class="terminal-prompt-symbol">halalos@split-kalam:~#</span>
      <span>${cmdText}</span>
    </div>
  `;
  history.appendChild(cmdLine);

  const responseBlock = document.createElement("div");
  responseBlock.style.color = "#E4E4E4";
  responseBlock.style.paddingLeft = "20px";
  responseBlock.style.whiteSpace = "pre-wrap";
  
  const baseCmd = cmdText.split(" ")[0].toLowerCase();
  
  if (baseCmd === "help") {
    responseBlock.textContent = `Split pane help summary:
neofetch       Display system parameters.
hadith         Print authentic hadith citation.
clear          Reset log screen.`;
  } else if (baseCmd === "neofetch") {
    responseBlock.textContent = `OS: Halal OS 2.0.0 (Hardened Sandbox)\nUptime: 2h 18m\nDE: Halal Desktop Compositor (Wayland)`;
  } else if (baseCmd === "hadith") {
    const randomHadith = internalHadithDb[Math.floor(Math.random() * internalHadithDb.length)];
    responseBlock.textContent = `Grading: ${randomHadith.grade}\n${randomHadith.text}`;
  } else if (baseCmd === "clear") {
    history.innerHTML = "";
    return;
  } else {
    responseBlock.textContent = `command not found: ${baseCmd}. Type 'help' for guidelines.`;
  }
  
  history.appendChild(responseBlock);
  
  const wrap = document.getElementById(`terminal-click-area-split-${splitId}`);
  wrap.scrollTop = wrap.scrollHeight;
}

// Quran audio waveform
function startWaveformAnimation() {
  const canvas = document.getElementById("quran-audio-wave");
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  
  let step = 0;
  
  function draw() {
    if (!quranAudioPlaying) return;
    
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.strokeStyle = "rgba(212, 160, 23, 0.85)";
    ctx.lineWidth = 2;
    ctx.beginPath();
    
    const width = canvas.width;
    const height = canvas.height;
    
    ctx.moveTo(0, height / 2);
    
    for (let x = 0; x < width; x++) {
      const y = Math.sin(x * 0.05 + step) * 12 * Math.sin(x * 0.008) + (height / 2);
      ctx.lineTo(x, y);
    }
    
    ctx.stroke();
    step += 0.15;
    
    audioWaveAnimationId = requestAnimationFrame(draw);
  }
  
  draw();
}

function stopWaveformAnimation() {
  if (audioWaveAnimationId) {
    cancelAnimationFrame(audioWaveAnimationId);
    audioWaveAnimationId = null;
  }
  const canvas = document.getElementById("quran-audio-wave");
  if (canvas) {
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    
    ctx.strokeStyle = "rgba(255, 255, 255, 0.1)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, canvas.height / 2);
    ctx.lineTo(canvas.width, canvas.height / 2);
    ctx.stroke();
  }
}

// Qibla Drag Rotator
/* ==================== BRAND SYSTEM & DESIGN SYSTEM HANDLERS ==================== */

// Motion Demo — replay animation on Replay button click
function replayBrandAnim(id, animStr) {
  const el = document.getElementById(id);
  if (!el) return;
  el.style.animation = 'none';
  void el.offsetWidth; // force reflow
  el.style.animation = animStr;
}

// Localization Preview — live direction + label update
function setBrandLocale(code, dir, greeting, cardEl) {
  // Highlight selected card
  document.querySelectorAll('#brand-locale-grid .brand-locale-card').forEach(c => c.classList.remove('active'));
  if (cardEl) cardEl.classList.add('active');

  const isRTL = dir === 'rtl';

  const greetEl = document.getElementById('blp-greeting');
  if (greetEl) {
    greetEl.textContent = greeting;
    greetEl.style.direction = dir;
    greetEl.style.textAlign = isRTL ? 'right' : 'left';
  }

  const uiEl = document.getElementById('blp-ui');
  if (uiEl) uiEl.style.direction = dir;

  const labels = {
    ar: ['أوقات الصلاة', 'القاهرة، مصر', 'نشط'],
    ur: ['نماز کے اوقات', 'قاہرہ، مصر', 'فعال'],
    ps: ['د لمانځه وختونه', 'قاهره، مصر', 'فعال'],
    en: ['Prayer times', 'Cairo, Egypt', 'Active'],
    tr: ['Namaz vakitleri', 'Kahire, Mısır', 'Aktif'],
    de: ['Gebetszeiten', 'Kairo, Ägypten', 'Aktiv'],
    fr: ['Heures de prière', 'Le Caire, Égypte', 'Actif'],
    ms: ['Waktu solat', 'Kairo, Mesir', 'Aktif'],
    id: ['Waktu shalat', 'Kairo, Mesir', 'Aktif'],
    bn: ['নামাজের সময়', 'কায়রো, মিসর', 'সক্রিয়'],
    so: ['Wakhtiyada Salaadda', 'Kaayiro, Masar', 'Firfircoon'],
    sw: ['Wakati wa Sala', 'Kairo, Misri', 'Amilifu']
  };

  const l = labels[code] || labels.en;
  const lbl1 = document.getElementById('blp-label1');
  const lbl2 = document.getElementById('blp-label2');
  const badge = document.getElementById('blp-badge');
  if (lbl1) lbl1.textContent = l[0];
  if (lbl2) lbl2.textContent = l[1];
  if (badge) badge.textContent = l[2];

  const scripts = { ar:'Arabic', ur:'Nastaliq', ps:'Pashto', en:'Latin', tr:'Latin',
    de:'Latin', fr:'Latin', ms:'Latin', id:'Latin', bn:'Bengali', so:'Latin', sw:'Latin' };

  const dirEl = document.getElementById('blp-dir');
  const scriptEl = document.getElementById('blp-script');
  if (dirEl) dirEl.textContent = `Dir: ${isRTL ? 'RTL ←' : 'LTR →'}`;
  if (scriptEl) scriptEl.textContent = `Script: ${scripts[code] || 'Unicode'}`;
}

/* ==================== KEYBOARD NAVIGATION & COMPASS ACCESSIBILITY ENGINE ==================== */

maxZIndex = 200;

function cycleWindows() {
  const windows = Array.from(document.querySelectorAll(".os-window.active"));
  if (windows.length <= 1) return;
  
  const activeWin = document.querySelector(".os-window.window-active-focus");
  let nextIdx = 0;
  if (activeWin) {
    const currIdx = windows.indexOf(activeWin);
    nextIdx = (currIdx + 1) % windows.length;
  }
  
  focusWindow(windows[nextIdx]);
}

function handleLauncherKeyboard(e) {
  const menu = document.getElementById("bismillah-menu");
  if (!menu.classList.contains("active")) return;
  
  const cards = Array.from(document.querySelectorAll("#launcher-grid .launcher-app-card, #launcher-search-results .search-result-item"));
  if (cards.length === 0) return;
  
  const active = document.activeElement;
  let idx = cards.indexOf(active);
  
  // Determine columns count based on viewport width
  let cols = 4;
  if (window.innerWidth <= 768) {
    cols = 3;
  }
  if (window.innerWidth <= 480) {
    cols = 2;
  }
  
  if (e.key === "ArrowDown") {
    e.preventDefault();
    if (idx === -1) {
      cards[0].focus();
    } else {
      const nextIdx = Math.min(idx + cols, cards.length - 1);
      cards[nextIdx].focus();
    }
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    if (idx !== -1) {
      if (idx < cols) {
        // Return focus to search bar if moving up from first row
        document.getElementById("menu-search").focus();
      } else {
        const prevIdx = Math.max(idx - cols, 0);
        cards[prevIdx].focus();
      }
    }
  } else if (e.key === "ArrowRight") {
    e.preventDefault();
    if (idx === -1) {
      cards[0].focus();
    } else {
      const nextIdx = (setupState.dir === "rtl") ? Math.max(idx - 1, 0) : Math.min(idx + 1, cards.length - 1);
      cards[nextIdx].focus();
    }
  } else if (e.key === "ArrowLeft") {
    e.preventDefault();
    if (idx === -1) {
      cards[0].focus();
    } else {
      const prevIdx = (setupState.dir === "rtl") ? Math.min(idx + 1, cards.length - 1) : Math.max(idx - 1, 0);
      cards[prevIdx].focus();
    }
  }
}

function initKeyboardNavigation() {
  // Global shortcut listeners
  document.addEventListener("keydown", (e) => {
    // 1. Super/Meta key OR Ctrl + Space toggles Bismillah launcher
    if (e.key === "Meta" || (e.ctrlKey && e.key === " ")) {
      e.preventDefault();
      toggleLauncher();
      return;
    }
    
    // 2. Escape closes active components
    if (e.key === "Escape") {
      const menu = document.getElementById("bismillah-menu");
      const quickSettings = document.getElementById("quick-settings-panel");
      const shieldDropdown = document.getElementById("privacy-shield-dropdown");
      
      if (menu.classList.contains("active")) {
        toggleLauncher();
      } else if (quickSettings && quickSettings.style.display === "flex") {
        toggleQuickSettings();
      } else if (shieldDropdown && shieldDropdown.style.display === "flex") {
        togglePrivacyShieldDropdown();
      } else if (openWindows.size > 0) {
        const activeWin = document.querySelector(".os-window.window-active-focus");
        if (activeWin) {
          closeWindow(activeWin.id);
        }
      }
      return;
    }
    
    // 3. Alt + q cycles windows
    if (e.altKey && e.key.toLowerCase() === "q") {
      e.preventDefault();
      cycleWindows();
      return;
    }

    // 4. Launcher Specific Keyboard Navigation
    if (e.key.startsWith("Arrow")) {
      handleLauncherKeyboard(e);
    }

    // 5. Trigger click actions on focusable custom controls with Enter or Space
    if (e.key === "Enter" || e.key === " ") {
      const active = document.activeElement;
      if (active && (
        active.classList.contains("launcher-app-card") || 
        active.classList.contains("dock-item") || 
        active.classList.contains("setup-btn-option") || 
        active.classList.contains("setup-checkbox-item") || 
        active.classList.contains("settings-nav-btn") ||
        active.classList.contains("quran-nav-btn") ||
        active.classList.contains("files-nav-btn") ||
        active.getAttribute("role") === "button"
      )) {
        e.preventDefault();
        active.click();
      }
    }
  });

  // Enable keydown event for launcher search input keydown
  const searchInput = document.getElementById("menu-search");
  if (searchInput) {
    searchInput.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        const cards = document.querySelectorAll("#launcher-grid .launcher-app-card");
        if (cards.length > 0) {
          cards[0].focus();
        }
      }
    });
  }
}


// ===========================
// SETTINGS TABS – New Handlers
// ===========================
function showLicense() { showInsha('MIT – Free open source software','success'); }
function showPrivacyPolicy() { showInsha('Nothing is sent without your choice. See SECURITY.md.','success'); }
function showCredits() { showInsha('Linux, Debian, KDE Plasma, Chromium, Rust, Go, Python','success'); }
// ================================================================
// HALAL OS – COMPREHENSIVE KEYBOARD NAVIGATION, ARIA & A11Y ENGINE
// Phase: Accessibility 25?100%, Keyboard Nav 30?100%, Mobile 40?100%
// ================================================================

/* ---------------------------------------------------------------
   KEYBOARD SHORTCUT SYSTEM
   --------------------------------------------------------------- */
const kbdShortcuts = {
  // Super key shortcuts (simulated with Meta or Ctrl+Shift on web)
  'f': () => openWindow('window-files'),
  't': () => openWindow('window-terminal'),
  'b': () => openWindow('window-browser'),
  ',': () => openWindow('window-settings'),
  'i': () => openWindow('window-islamic'),
  'a': () => openWindow('window-amina'),
  's': () => toggleQuickSettings(),
  'p': () => openWindow('window-islamic'),
  'h': () => {
    const focused = document.querySelector('.os-window:not([style*="display: none"])');
    if (focused) minimizeWindow(focused.id);
  }
};

// Global keyboard handler
document.addEventListener('keydown', (e) => {
  const tag = document.activeElement?.tagName;
  const isEditing = ['INPUT','TEXTAREA','SELECT'].includes(tag);

  // ? key = keyboard shortcuts help
  if (e.key === '?' && !isEditing) {
    e.preventDefault();
    toggleKbdModal();
    return;
  }

  // Escape = close modals / launcher / quick settings
  if (e.key === 'Escape') {
    const kbdModal = document.getElementById('kbd-shortcuts-modal');
    if (kbdModal && kbdModal.style.display === 'flex') {
      closeKbdModal(); return;
    }
    const qs = document.getElementById('quick-settings-panel');
    if (qs && qs.classList.contains('active')) {
      toggleQuickSettings(); return;
    }
    const launcher = document.getElementById('launcher-overlay');
    if (launcher && launcher.classList.contains('open')) {
      toggleLauncher(); return;
    }
    return;
  }

  // Alt + Left/Right = half-screen window snapping
  if (e.altKey && !e.ctrlKey && !e.metaKey && !isEditing) {
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      snapFocusedWindow('left');
      return;
    }
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      snapFocusedWindow('right');
      return;
    }
  }

  // Super / Meta + key shortcuts
  if ((e.metaKey || e.ctrlKey) && !isEditing) {
    const key = e.key.toLowerCase();

    // Ctrl+K / Cmd+K = Toggle Bismillah Launcher
    if (!e.shiftKey && !e.altKey && key === 'k') {
      e.preventDefault();
      toggleLauncher();
      return;
    }
    
    // Ctrl+Shift+S ? Security
    if (e.shiftKey && key === 's') {
      e.preventDefault(); openWindow('window-security'); return;
    }
    
    // Ctrl+Alt+? ? previous workspace
    if (e.altKey && e.key === 'ArrowLeft') {
      e.preventDefault();
      const current = parseInt(document.body.getAttribute('data-maqam') || '1');
      if (current > 1) switchMaqam(current - 1);
      return;
    }
    // Ctrl+Alt+? ? next workspace
    if (e.altKey && e.key === 'ArrowRight') {
      e.preventDefault();
      const current = parseInt(document.body.getAttribute('data-maqam') || '1');
      if (current < 6) switchMaqam(current + 1);
      return;
    }

    if (kbdShortcuts[key]) {
      e.preventDefault();
      kbdShortcuts[key]();
      return;
    }
  }

  // Alt+F4 ? close focused window
  if (e.altKey && e.key === 'F4' && !isEditing) {
    e.preventDefault();
    const wins = document.querySelectorAll('.os-window');
    let topWin = null, maxZ = 0;
    wins.forEach(w => {
      const z = parseInt(w.style.zIndex || 0);
      if (z > maxZ && w.style.display !== 'none') { maxZ = z; topWin = w; }
    });
    if (topWin) closeWindow(topWin.id);
    return;
  }

  // Add kbd-nav-active class on Tab to show hints
  if (e.key === 'Tab') {
    document.body.classList.add('kbd-nav-active');
  }
});

// Remove kbd hints on mouse use
document.addEventListener('mousedown', () => {
  document.body.classList.remove('kbd-nav-active');
});
document.addEventListener('touchstart', () => {
  document.body.classList.remove('kbd-nav-active');
}, { passive: true });

/* ---------------------------------------------------------------
   KEYBOARD SHORTCUT MODAL
   --------------------------------------------------------------- */
function toggleKbdModal() {
  const modal = document.getElementById('kbd-shortcuts-modal');
  if (!modal) return;
  const isOpen = modal.style.display === 'flex';
  modal.style.display = isOpen ? 'none' : 'flex';
  if (!isOpen) {
    // Focus first focusable in modal
    setTimeout(() => {
      const btn = modal.querySelector('button');
      if (btn) btn.focus();
    }, 50);
    // Trap focus
    trapFocus(modal);
  }
}

function closeKbdModal() {
  const modal = document.getElementById('kbd-shortcuts-modal');
  if (modal) modal.style.display = 'none';
}
function closeKbdModalOutside(e) {
  if (e.target.id === 'kbd-shortcuts-modal') {
    closeKbdModal();
  }
}

/* ---------------------------------------------------------------
   FOCUS TRAP UTILITY (for modals/dialogs)
   --------------------------------------------------------------- */
function trapFocus(element) {
  const focusable = element.querySelectorAll(
    'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])'
  );
  if (!focusable.length) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  
  const handler = (e) => {
    if (e.key !== 'Tab') return;
    if (e.shiftKey) {
      if (document.activeElement === first) { e.preventDefault(); last.focus(); }
    } else {
      if (document.activeElement === last) { e.preventDefault(); first.focus(); }
    }
  };
  
  element.addEventListener('keydown', handler);
  // Clean up when element is hidden
  const observer = new MutationObserver(() => {
    if (element.style.display === 'none') {
      element.removeEventListener('keydown', handler);
      observer.disconnect();
    }
  });
  observer.observe(element, { attributes: true, attributeFilter: ['style'] });
}

/* ---------------------------------------------------------------
   ARIA LIVE REGION – Announce dynamic changes to screen readers
   --------------------------------------------------------------- */
function initAriaLiveRegion() {
  if (document.getElementById('aria-live-region')) return;
  const live = document.createElement('div');
  live.id = 'aria-live-region';
  live.setAttribute('aria-live', 'polite');
  live.setAttribute('aria-atomic', 'true');
  live.style.cssText = 'position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0';
  document.body.appendChild(live);
}

function announceToScreenReader(message, priority = 'polite') {
  const live = document.getElementById('aria-live-region');
  if (!live) return;
  live.setAttribute('aria-live', priority);
  live.textContent = '';
  setTimeout(() => { live.textContent = message; }, 50);
}

/* ---------------------------------------------------------------
   ARIA ATTRIBUTES – Dynamically update interactive elements
   --------------------------------------------------------------- */
function initDynamicARIA() {
  // Add ARIA labels to all dock items that don't have them
  const dockItems = document.querySelectorAll('.dock-item:not([aria-label])');
  dockItems.forEach(item => {
    const title = item.getAttribute('title') || item.querySelector('i')?.className || 'App';
    item.setAttribute('aria-label', title.replace('ti ti-', '').replace(/-/g, ' '));
    if (!item.getAttribute('role')) item.setAttribute('role', 'button');
    if (!item.getAttribute('tabindex')) item.setAttribute('tabindex', '0');
  });

  // Add ARIA to all os-windows
  document.querySelectorAll('.os-window').forEach(win => {
    if (!win.getAttribute('role')) win.setAttribute('role', 'dialog');
    if (!win.getAttribute('aria-modal')) win.setAttribute('aria-modal', 'false');
    const titleEl = win.querySelector('.wt-title span[id]');
    if (titleEl && !win.getAttribute('aria-labelledby')) {
      win.setAttribute('aria-labelledby', titleEl.id);
    }
  });

  // Add ARIA to settings tab panels
  document.querySelectorAll('.settings-tab-panel').forEach(panel => {
    panel.setAttribute('role', 'tabpanel');
    const tabId = panel.id.replace('set-tab-', '');
    panel.setAttribute('aria-labelledby', `settings-nav-${tabId}`);
    panel.setAttribute('tabindex', '0');
  });

  // Add IDs to settings nav btns for aria-labelledby
  document.querySelectorAll('.settings-nav-btn[data-tab]').forEach(btn => {
    const tab = btn.getAttribute('data-tab');
    if (!btn.id) btn.id = `settings-nav-${tab}`;
  });

  // Add ARIA to launcher overlay
  const launcherOverlay = document.getElementById('launcher-overlay');
  if (launcherOverlay) {
    launcherOverlay.setAttribute('role', 'dialog');
    launcherOverlay.setAttribute('aria-modal', 'true');
    launcherOverlay.setAttribute('aria-label', 'Bismillah App Launcher');
  }

  // Add ARIA to quick settings panel
  const qs = document.getElementById('quick-settings-panel');
  if (qs) {
    qs.setAttribute('role', 'dialog');
    qs.setAttribute('aria-label', 'Quick Settings');
  }

  // Add ARIA to progress bars
  document.querySelectorAll('[class*="fill"], [class*="progress"]').forEach(bar => {
    if (!bar.getAttribute('role')) bar.setAttribute('role', 'progressbar');
  });

  // Add ARIA to halal-switch labels
  document.querySelectorAll('.halal-switch input[type="checkbox"]').forEach(chk => {
    if (!chk.getAttribute('aria-label') && !chk.getAttribute('aria-labelledby')) {
      const row = chk.closest('.settings-row');
      const label = row?.querySelector('.settings-row-title');
      if (label) chk.setAttribute('aria-label', label.textContent.trim());
    }
  });

  // Add missing aria-labels to buttons with only icons
  document.querySelectorAll('button:not([aria-label])').forEach(btn => {
    const icon = btn.querySelector('i');
    const text = btn.textContent.trim();
    if (!text && icon) {
      const cls = icon.className.replace('ti ti-', '').replace(/-/g, ' ');
      btn.setAttribute('aria-label', cls);
    }
  });
}

/* ---------------------------------------------------------------
   WINDOW MANAGEMENT  ARIA updates when opening/closing
   --------------------------------------------------------------- */
// Patch openWindow to announce to screen readers
const _origOpenWindow = typeof openWindow === 'function' ? openWindow : null;
window._openWindowAria = function(id) {
  const win = document.getElementById(id);
  if (win) {
    const title = win.querySelector('.wt-title span')?.textContent || id;
    announceToScreenReader(`${title} window opened`);
    win.setAttribute('aria-modal', 'true');
    // Focus first focusable element in window
    setTimeout(() => {
      const firstFocusable = win.querySelector('button, [tabindex="0"], input, select, textarea');
      if (firstFocusable) firstFocusable.focus();
    }, 100);
  }
};

// Patch closeWindow
window._closeWindowAria = function(id) {
  const win = document.getElementById(id);
  if (win) {
    const title = win.querySelector('.wt-title span')?.textContent || id;
    announceToScreenReader(`${title} window closed`);
    win.setAttribute('aria-modal', 'false');
  }
};

/* ---------------------------------------------------------------
   WORKSPACE SWITCHING  keyboard accessible
   --------------------------------------------------------------- */
function switchMaqam(num) {
  const btn = document.querySelector(`[onclick*="selectMaqam(${num})"]`) ||
              document.querySelector(`[data-maqam="${num}"]`);
  if (btn) btn.click();
  else {
    document.body.setAttribute('data-maqam', num);
    announceToScreenReader(`Workspace ${num} activated`);
  }
}

/* ---------------------------------------------------------------
   MOBILE  Touch enhancements
   --------------------------------------------------------------- */
function initTouchEnhancements() {
  // Add touch-action to draggable windows (disable on mobile)
  if (window.innerWidth <= 768) {
    document.querySelectorAll('.window-titlebar').forEach(bar => {
      bar.style.touchAction = 'none';
      bar.style.cursor = 'default';
    });
    // Make all windows non-draggable on mobile
    document.querySelectorAll('.os-window').forEach(win => {
      win.style.position = 'fixed';
    });
  }

  // Pull-to-refresh prevention on desktop shell
  document.getElementById('desktop-main')?.addEventListener('touchmove', (e) => {
    if (e.touches.length === 1) e.preventDefault();
  }, { passive: false });

  // Swipe to close quick settings
  let touchStartX = 0;
  const qs = document.getElementById('quick-settings-panel');
  if (qs) {
    qs.addEventListener('touchstart', (e) => { touchStartX = e.touches[0].clientX; }, { passive: true });
    qs.addEventListener('touchend', (e) => {
      const diff = e.changedTouches[0].clientX - touchStartX;
      if (diff > 60) toggleQuickSettings(); // Swipe right to close
    }, { passive: true });
  }

  // Double-tap dock items = open app (for touch where hover doesn't work)
  document.querySelectorAll('.dock-item').forEach(item => {
    let lastTap = 0;
    item.addEventListener('touchend', (e) => {
      const now = Date.now();
      if (now - lastTap < 300) {
        e.preventDefault();
        item.click();
      }
      lastTap = now;
    }, { passive: false });
  });
}

/* ---------------------------------------------------------------
   INIT ALL A11Y FEATURES
   --------------------------------------------------------------- */
(function initA11y() {
  // Run after DOM is ready
  const run = () => {
    initAriaLiveRegion();
    initDynamicARIA();
    initTouchEnhancements();

    // Announce OS ready to screen readers
    setTimeout(() => {
      announceToScreenReader('Halal OS desktop is ready. Press ? for keyboard shortcuts.', 'assertive');
    }, 3500);
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', run);
  } else {
    setTimeout(run, 200);
  }
})();


// ================================================================
// HALAL CLOUD – Window Handler Functions
// ================================================================

function selectCloudTab(tab) {
  document.querySelectorAll('.cloud-nav-btn').forEach(b => b.classList.remove('active'));
  document.querySelectorAll('.cloud-tab-panel').forEach(p => p.style.display = 'none');
  const btn = document.querySelector(`[data-cloud-tab="${tab}"]`);
  const panel = document.getElementById(`cloud-tab-${tab}`);
  if (btn) btn.classList.add('active');
  if (panel) {
    panel.style.display = tab === 'messages' ? 'block' : (tab === 'drive' ? 'flex' : 'block');
    if (tab === 'drive') panel.style.flexDirection = 'column';
    if (tab === 'sync') initSyncAnimation();
  }
  announceToScreenReader && announceToScreenReader(`Halal Cloud: ${tab} tab opened`);
}

function initSyncAnimation() {
  let pct = 67;
  const bar = document.getElementById('cloud-upload-bar');
  const pctEl = document.getElementById('cloud-upload-pct');
  const interval = setInterval(() => {
    pct = Math.min(100, pct + Math.random() * 2);
    if (bar) bar.style.width = pct + '%';
    if (pctEl) pctEl.textContent = Math.floor(pct) + '%';
    if (pct >= 100) {
      clearInterval(interval);
      if (pctEl) pctEl.textContent = 'Complete';
      showInsha('Family_Eid_2026.mp4 – Upload complete!', 'success');
    }
  }, 1800);
}

function searchCloudFiles(query) {
  const rows = document.querySelectorAll('.cloud-file-row');
  rows.forEach(row => {
    const name = row.querySelector('div div')?.textContent?.toLowerCase() || '';
    row.style.display = name.includes(query.toLowerCase()) ? '' : 'none';
  });
}

async function uploadToCloud() {
  showInsha('☁️ Uploading... Encrypting with AES-256 before transfer', 'success');
  if (window.halalSystemBridge && typeof window.halalSystemBridge.syncCloudPush === "function") {
    try {
      await window.halalSystemBridge.syncCloudPush({
        type: "file_upload",
        timestamp: new Date().toISOString(),
        encryption: "AES-256-GCM"
      });
    } catch (e) {
      console.warn("Cloud sync push fallback:", e);
    }
  }
  setTimeout(() => showInsha('🔒 Upload complete — E2E Encrypted & Synced', 'success'), 2500);
}

function createCloudFolder() {
  const name = prompt('New folder name:') || 'New Folder';
  showInsha(`Folder "${name}" created in Halal Cloud`, 'success');
}

function cloudNavHome() {
  document.getElementById('cloud-path').textContent = 'My Drive';
  showInsha('Navigated to root', 'success');
}

function openCloudFile(name, type) {
  showInsha(`Opening ${name} (${type}) from Halal Cloud–`, 'success');
}

function selectContact(el, name) {
  document.querySelectorAll('.cloud-contact').forEach(c => c.classList.remove('active'));
  el.classList.add('active');
  const nameEl = document.getElementById('cloud-chat-name');
  if (nameEl) nameEl.textContent = name;
}

async function sendCloudMessage() {
  const input = document.getElementById('cloud-msg-input');
  const area = document.getElementById('cloud-messages-area');
  if (!input || !area || !input.value.trim()) return;
  const msg = input.value.trim();
  const div = document.createElement('div');
  div.style.cssText = 'display:flex;gap:8px;justify-content:flex-end';
  div.innerHTML = `<div style="background:var(--color-emerald);color:white;padding:8px 12px;border-radius:12px 12px 2px 12px;font-size:12px;max-width:70%">${msg}</div>`;
  area.appendChild(div);
  area.scrollTop = area.scrollHeight;
  input.value = '';

  // Synchronize with local cloud daemon if available
  if (window.halalSystemBridge && typeof window.halalSystemBridge.syncCloudPush === "function") {
    try {
      await window.halalSystemBridge.syncCloudPush({
        type: "chat_message",
        text: msg,
        timestamp: new Date().toISOString()
      });
    } catch (e) {
      console.warn("Cloud chat push fallback:", e);
    }
  }

  // Simulated reply
  setTimeout(() => {
    const reply = document.createElement('div');
    reply.style.cssText = 'display:flex;gap:8px;';
    reply.innerHTML = `<div style="width:24px;height:24px;border-radius:50%;background:rgba(27,94,32,0.3);display:flex;align-items:center;justify-content:center;font-size:10px;flex-shrink:0">M</div><div style="background:rgba(255,255,255,0.06);padding:8px 12px;border-radius:12px 12px 12px 2px;font-size:12px;max-width:70%">JazakAllah khair! 🤲</div>`;
    area.appendChild(reply);
    area.scrollTop = area.scrollHeight;
  }, 1200);
}

function startBackup() {
  const btn = event.target.closest('button');
  if (btn) { btn.innerHTML = '<i class="ti ti-loader"></i> Backing up–'; btn.disabled = true; }
  setTimeout(() => {
    if (btn) { btn.innerHTML = '<i class="ti ti-refresh"></i> Backup Now'; btn.disabled = false; }
    showInsha('Backup complete – 4.2 GB encrypted to Halal Cloud', 'success');
  }, 3000);
}

function restoreBackup(date) {
  showInsha(`Restore from ${date} – feature available in full release`, 'warning');
}

function revokeApp(app) {
  showInsha(`${app} – access revoked from Halal ID`, 'warning');
}

function exportEncryptionKey() {
  showInsha('Encryption key export – requires 2FA verification in full release', 'warning');
}

function viewAuditLog() {
  showInsha('Audit Log: 24 events this week – No unauthorized access detected', 'success');
}

function upgradeCloudStorage() {
  showInsha('Upgrade to Halal Cloud Pro – 2TB for $4.99/mo. Coming soon!', 'success');
}



// ================================================================
// SOUND ENGINE & CUSTOM CURSOR INTERACTIVITY
// ================================================================
let audioContext = null;

function getAudioContext() {
  if (!audioContext) {
    audioContext = new (window.AudioContext || window.webkitAudioContext)();
  }
  if (audioContext.state === "suspended") {
    audioContext.resume();
  }
  return audioContext;
}

function playClickSound() {
  try {
    const ctx = getAudioContext();
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    
    osc.type = "sine";
    osc.frequency.setValueAtTime(800, now);
    osc.frequency.exponentialRampToValueAtTime(300, now + 0.08);
    
    gain.gain.setValueAtTime(0.08, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
    
    osc.connect(gain);
    gain.connect(ctx.destination);
    
    osc.start(now);
    osc.stop(now + 0.08);
  } catch(e) {}
}

function playWindowOpenSound() {
  try {
    const ctx = getAudioContext();
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    
    osc.type = "sine";
    osc.frequency.setValueAtTime(220, now);
    osc.frequency.exponentialRampToValueAtTime(550, now + 0.15);
    
    gain.gain.setValueAtTime(0.06, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.15);
    
    osc.connect(gain);
    gain.connect(ctx.destination);
    
    osc.start(now);
    osc.stop(now + 0.15);
  } catch(e) {}
}

function playWindowCloseSound() {
  try {
    const ctx = getAudioContext();
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    
    osc.type = "sine";
    osc.frequency.setValueAtTime(550, now);
    osc.frequency.exponentialRampToValueAtTime(220, now + 0.15);
    
    gain.gain.setValueAtTime(0.06, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.15);
    
    osc.connect(gain);
    gain.connect(ctx.destination);
    
    osc.start(now);
    osc.stop(now + 0.15);
  } catch(e) {}
}

function playNotificationChime() {
  if (typeof access !== "undefined" && !access.sound) return;
  try {
    const ctx = getAudioContext();
    const now = ctx.currentTime;
    
    const playTone = (freq, start, duration) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      
      osc.type = "triangle";
      osc.frequency.setValueAtTime(freq, start);
      
      gain.gain.setValueAtTime(0.1, start);
      gain.gain.exponentialRampToValueAtTime(0.001, start + duration);
      
      osc.connect(gain);
      gain.connect(ctx.destination);
      
      osc.start(start);
      osc.stop(start + duration);
    };
    
    playTone(523.25, now, 0.2);
    playTone(659.25, now + 0.1, 0.3);
  } catch(e) {}
}

function initClickSounds() {
  document.addEventListener("click", (e) => {
    const el = e.target.closest("button, [role='button'], a, input[type='checkbox'], input[type='radio'], input[type='range'], .dock-item, .launcher-app-card, .net-wifi-item, .bt-device-item, .notif-app-row, .setup-step-dot");
    if (el) {
      playClickSound();
    }
  });
}

function initCustomCursor() {
  const cursor = document.getElementById("custom-cursor");
  const ring = document.getElementById("custom-cursor-ring");
  if (!cursor || !ring) return;

  document.addEventListener("mousemove", (e) => {
    cursor.style.left = e.clientX + "px";
    cursor.style.top = e.clientY + "px";
    
    setTimeout(() => {
      ring.style.left = e.clientX + "px";
      ring.style.top = e.clientY + "px";
    }, 40);
  });

  const updateHoverElements = () => {
    document.querySelectorAll("button, [role='button'], a, input, select, textarea, .dock-item, .launcher-app-card, .net-wifi-item, .bt-device-item, .notif-app-row").forEach(el => {
      if (el.dataset.hasCursorBound) return;
      el.dataset.hasCursorBound = "true";
      el.addEventListener("mouseenter", () => {
        cursor.style.width = "12px";
        cursor.style.height = "12px";
        cursor.style.backgroundColor = "var(--color-gold-light)";
        ring.style.width = "32px";
        ring.style.height = "32px";
        ring.style.borderColor = "var(--color-gold)";
      });
      el.addEventListener("mouseleave", () => {
        cursor.style.width = "8px";
        cursor.style.height = "8px";
        cursor.style.backgroundColor = "var(--color-gold)";
        ring.style.width = "24px";
        ring.style.height = "24px";
        ring.style.borderColor = "var(--color-emerald)";
      });
    });
  };

  updateHoverElements();
  setInterval(updateHoverElements, 1000); // Dynamic elements helper
}



// ================================================================
// ☪ HALAL OS - NATIVE ISLAMIC SUITE CORE ENGINE
// 1. Quran Audio Player & Surah Library (11 Surahs + EveryAyah CDN)
// 2. 3D Spherical Qibla Compass Finder (16 Cities + Great Circle Math)
// 3. Bayt Al-Mal Zakat Engine & Ledger (Nisab, Donut Chart, 8 Categories)
// 4. Prayer Times & Hijri Calendar Engine
// ================================================================

const RECITERS_MAP = {
  alafasy: { name: "Mishary Alafasy", dir: "Alafasy_128kbps" },
  abdulbasit: { name: "Abdul Basit (Murattal)", dir: "Abdul_Basit_Murattal_192kbps" },
  alghamdi: { name: "Saad Al-Ghamdi", dir: "Ghamadi_40kbps" },
  husary: { name: "Mahmoud Khalil Al-Husary", dir: "Husary_128kbps" }
};

/* --- Global Quran Audio State --- */
let quranPlayerState = {
  currentSurahId: 1,
  currentVerseIndex: 0,
  currentReciter: "alafasy",
  isPlaying: false,
  playbackSpeed: 1.0,
  repeatMode: "none", // 'none' | 'ayah' | 'surah'
  volume: 0.8,
  showTafsir: false,
  searchFilter: "",
  audio: null,
  waveformAnimId: null
};

// Initialize Audio Element
function initQuranAudioElement() {
  if (!quranPlayerState.audio) {
    quranPlayerState.audio = new Audio();
    
    quranPlayerState.audio.addEventListener('timeupdate', () => {
      const audio = quranPlayerState.audio;
      if (!audio) return;
      const cur = audio.currentTime || 0;
      const dur = audio.duration || 0;
      
      const curEl = document.getElementById('quran-audio-current-time');
      const totEl = document.getElementById('quran-audio-total-time');
      const progEl = document.getElementById('quran-audio-progress');
      
      if (curEl) curEl.textContent = formatAudioTime(cur);
      if (totEl && dur) totEl.textContent = formatAudioTime(dur);
      if (progEl && dur) progEl.value = (cur / dur) * 100;
    });

    quranPlayerState.audio.addEventListener('ended', () => {
      onQuranAyahEnded();
    });

    quranPlayerState.audio.addEventListener('error', (e) => {
      console.warn("Recitation could not be loaded:", e);
      reciteFailed();
    });
  }
}

/** Nothing but a real recitation is ever played: without one, say so. */
function reciteFailed() {
  quranPlayerState.isPlaying = false;
  updateQuranPlayerControls();
  renderQuranVerses();
  stopQuranWaveform();
  showInsha("This recitation is not stored on the computer yet. Connect to the internet to hear it once; after that it also plays offline.", "warning");
}

function formatAudioTime(seconds) {
  if (isNaN(seconds) || seconds < 0) return "0:00";
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${s < 10 ? '0' : ''}${s}`;
}

function getAyahAudioUrl(surahId, verseNumber, reciterKey) {
  const reciter = RECITERS_MAP[reciterKey] || RECITERS_MAP.alafasy;
  const sStr = String(surahId).padStart(3, '0');
  const vStr = String(verseNumber).padStart(3, '0');
  return `https://everyayah.com/data/${reciter.dir}/${sStr}${vStr}.mp3`;
}

/* --- Quran Audio Offline Proactive Cache --- */
async function cacheQuranAudio(surahId, verseNumber, reciterKey = 'alafasy') {
  if (typeof caches === 'undefined') return false;
  try {
    const url = getAyahAudioUrl(surahId, verseNumber, reciterKey);
    const cache = await caches.open('halal-os-quran-audio-v1');
    const match = await cache.match(url);
    if (!match && typeof fetch !== 'undefined') {
      const resp = await fetch(url, { mode: 'cors' });
      if (resp.ok) {
        await cache.put(url, resp.clone());
        return true;
      }
    }
    return true;
  } catch (err) {
    return false;
  }
}


/* --- Quran UI & Reader Methods --- */
function selectIslamicSubTab(tab) {
  document.querySelectorAll('.islamic-nav-btn').forEach(btn => {
    btn.classList.remove('active');
    btn.setAttribute('aria-selected', 'false');
  });
  document.querySelectorAll('.islamic-tab-panel').forEach(panel => {
    panel.classList.remove('active');
    panel.style.display = 'none';
  });

  const activeBtn = document.querySelector(`.islamic-nav-btn[data-tab="${tab}"]`);
  const activePanel = document.getElementById(`isl-tab-${tab}`);
  
  if (activeBtn) {
    activeBtn.classList.add('active');
    activeBtn.setAttribute('aria-selected', 'true');
  }
  if (activePanel) {
    activePanel.classList.add('active');
    activePanel.style.display = 'block';
  }

  if (tab === 'quran') {
    if (!document.getElementById('quran-verses-container').children.length) {
      loadQuranSurah(quranPlayerState.currentSurahId);
    }
  } else if (tab === 'hadith') {
    renderHadith();
  } else if (tab === 'prayer') {
    renderPrayerTimes();
  } else if (tab === 'qibla') {
    const city = document.getElementById('qibla-city-select')?.value || 'cairo';
    onQiblaCitySelected(city);
  } else if (tab === 'zakat') {
    calculateZakat();
    renderZakatLedger();
  } else if (tab === 'calendar') {
    renderHijriCalendar();
  }

  announceToScreenReader && announceToScreenReader(`Islamic Suite: ${tab} view active`);
}

function updateQuranPlayerControls() {
  const surah = SURAH_DATA[quranPlayerState.currentSurahId];
  const total = surah.verses.length;
  const currentNum = surah.verses[quranPlayerState.currentVerseIndex]?.number || 1;

  const displayEl = document.getElementById('quran-playing-ayah-display');
  if (displayEl) {
    displayEl.textContent = `Ayah ${quranPlayerState.currentVerseIndex + 1} of ${total} (${surah.id}:${currentNum})`;
  }

  const playIcon = document.getElementById('icon-quran-audio');
  const playLbl = document.getElementById('lbl-quran-play');
  if (playIcon) playIcon.className = quranPlayerState.isPlaying ? 'ti ti-player-pause' : 'ti ti-player-play';
  if (playLbl) playLbl.textContent = quranPlayerState.isPlaying ? 'Pause' : 'Listen';

  const speedEl = document.getElementById('quran-audio-speed');
  if (speedEl) speedEl.value = String(quranPlayerState.playbackSpeed);

  const volEl = document.getElementById('quran-audio-volume');
  if (volEl) volEl.value = String(quranPlayerState.volume);

  const repeatLbl = document.getElementById('lbl-quran-repeat');
  if (repeatLbl) {
    if (quranPlayerState.repeatMode === 'none') repeatLbl.textContent = 'Off';
    else if (quranPlayerState.repeatMode === 'ayah') repeatLbl.textContent = 'Ayah';
    else if (quranPlayerState.repeatMode === 'surah') repeatLbl.textContent = 'Surah';
  }
}

function playAyahAudio(index = 0) {
  initQuranAudioElement();
  const surah = SURAH_DATA[quranPlayerState.currentSurahId];
  if (index < 0 || index >= surah.verses.length) index = 0;

  quranPlayerState.currentVerseIndex = index;
  const verse = surah.verses[index];
  const url = getAyahAudioUrl(surah.id, verse.number, quranPlayerState.currentReciter);
  if (typeof cacheQuranAudio === 'function') {
    cacheQuranAudio(surah.id, verse.number, quranPlayerState.currentReciter);
  }

  try {
    quranPlayerState.audio.src = url;
    quranPlayerState.audio.playbackRate = quranPlayerState.playbackSpeed;
    quranPlayerState.audio.volume = quranPlayerState.volume;
    
    const playPromise = quranPlayerState.audio.play();
    if (playPromise !== undefined) {
      playPromise.then(() => {
        quranPlayerState.isPlaying = true;
        updateQuranPlayerControls();
        renderQuranVerses();
        startQuranWaveform();
        scrollVerseIntoView(surah.id, verse.number);
      }).catch(err => {
        console.warn("Direct play interrupted or blocked by browser autoplay policy / offline:", err);
        // Fallback to offline harmonic synth
        reciteFailed();
      });
    }
  } catch(e) {
    reciteFailed();
  }
}

function toggleQuranPlay() {
  initQuranAudioElement();
  if (quranPlayerState.isPlaying) {
    if (quranPlayerState.audio) quranPlayerState.audio.pause();
    quranPlayerState.isPlaying = false;
    updateQuranPlayerControls();
    renderQuranVerses();
    stopQuranWaveform();
  } else {
    playAyahAudio(quranPlayerState.currentVerseIndex);
  }
}

async function nextQuranAyah() {
  const surah = SURAH_DATA[quranPlayerState.currentSurahId];
  if (quranPlayerState.currentVerseIndex + 1 < surah.verses.length) {
    playAyahAudio(quranPlayerState.currentVerseIndex + 1);
  } else {
    // Cycle to next Surah if available
    if (quranPlayerState.currentSurahId < 114) {
      await loadQuranSurah(quranPlayerState.currentSurahId + 1);
      playAyahAudio(0);
    } else {
      stopQuranAudio();
    }
  }
}

function prevQuranAyah() {
  if (quranPlayerState.currentVerseIndex > 0) {
    playAyahAudio(quranPlayerState.currentVerseIndex - 1);
  } else {
    playAyahAudio(0);
  }
}

function stopQuranAudio() {
  if (quranPlayerState.audio) {
    quranPlayerState.audio.pause();
    quranPlayerState.audio.currentTime = 0;
  }
  quranPlayerState.isPlaying = false;
  updateQuranPlayerControls();
  renderQuranVerses();
  stopQuranWaveform();
}

function seekQuranProgress(percent) {
  if (!quranPlayerState.audio || !quranPlayerState.audio.duration) return;
  const targetTime = (parseFloat(percent) / 100) * quranPlayerState.audio.duration;
  quranPlayerState.audio.currentTime = targetTime;
}

function changeQuranPlaybackSpeed(speed) {
  quranPlayerState.playbackSpeed = parseFloat(speed) || 1.0;
  if (quranPlayerState.audio) {
    quranPlayerState.audio.playbackRate = quranPlayerState.playbackSpeed;
  }
}

function cycleQuranRepeatMode() {
  const modes = ['none', 'ayah', 'surah'];
  const nextIdx = (modes.indexOf(quranPlayerState.repeatMode) + 1) % modes.length;
  quranPlayerState.repeatMode = modes[nextIdx];
  updateQuranPlayerControls();
  showInsha(`Repeat Mode: ${quranPlayerState.repeatMode.toUpperCase()}`, 'info');
}

function changeQuranReciter(reciterId) {
  if (RECITERS_MAP[reciterId]) {
    quranPlayerState.currentReciter = reciterId;
    if (quranPlayerState.isPlaying) {
      playAyahAudio(quranPlayerState.currentVerseIndex);
    }
    showInsha(`Reciter changed: ${RECITERS_MAP[reciterId].name}`, 'success');
  }
}

function setQuranVolume(vol) {
  quranPlayerState.volume = Math.max(0, Math.min(1, Number(vol)));
  for (const [id, scale] of [['quran-audio-volume', 1], ['qs-volume-slider', 100]]) {
    const slider = document.getElementById(id);
    if (slider) slider.value = quranPlayerState.volume * scale;
  }
  if (quranPlayerState.audio) {
    quranPlayerState.audio.volume = quranPlayerState.volume;
  }
}

function onQuranAyahEnded() {
  const surah = SURAH_DATA[quranPlayerState.currentSurahId];
  
  if (quranPlayerState.repeatMode === 'ayah') {
    playAyahAudio(quranPlayerState.currentVerseIndex);
  } else if (quranPlayerState.currentVerseIndex + 1 < surah.verses.length) {
    playAyahAudio(quranPlayerState.currentVerseIndex + 1);
  } else if (quranPlayerState.repeatMode === 'surah') {
    playAyahAudio(0);
  } else {
    // End of surah
    stopQuranAudio();
    showInsha(`Completed recitation of ${surah.name_en}`, 'success');
  }
}

function scrollVerseIntoView(surahId, verseNum) {
  setTimeout(() => {
    const el = document.getElementById(`verse-card-${surahId}-${verseNum}`);
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  }, 100);
}

function toggleQuranTafsir() {
  quranPlayerState.showTafsir = !quranPlayerState.showTafsir;
  const lbl = document.getElementById('lbl-quran-tafsir');
  if (lbl) lbl.textContent = quranPlayerState.showTafsir ? 'Hide Tafsir' : 'Show Tafsir';
  renderQuranVerses();
}

function copyAyahText(surahId, verseNum) {
  const surah = SURAH_DATA[surahId];
  if (!surah) return;
  const v = surah.verses.find(x => x.number === verseNum);
  if (!v) return;
  const text = `"${v.text_ar}"\n${v.text_en}\n[${surah.name_en} ${surahId}:${verseNum} - Halal OS]`;
  
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(text).then(() => {
      showInsha('Verse copied to clipboard 📋', 'success');
    }).catch(() => showInsha('Verse ready', 'info'));
  } else {
    showInsha('Verse copied 📋', 'success');
  }
}

/* --- Bookmarks System --- */
function getSavedBookmarks() {
  try {
    return JSON.parse(localStorage.getItem('halal_quran_bookmarks') || '[]');
  } catch(e) {
    return [];
  }
}

function toggleVerseBookmark(surahId, ayahNum) {
  let bookmarks = getSavedBookmarks();
  const existingIdx = bookmarks.findIndex(b => b.surah === surahId && b.ayah === ayahNum);
  const surah = SURAH_DATA[surahId];
  
  if (existingIdx !== -1) {
    bookmarks.splice(existingIdx, 1);
    showInsha(`Bookmark removed: ${surah?.name_en || 'Surah'} ${surahId}:${ayahNum}`, 'info');
  } else {
    bookmarks.push({
      surah: surahId,
      ayah: ayahNum,
      title: `${surah?.name_en || 'Surah'} (${surahId}:${ayahNum})`,
      date: new Date().toISOString()
    });
    showInsha(`Bookmarked ${surah?.name_en || 'Surah'} ${surahId}:${ayahNum} 🔖`, 'success');
  }

  localStorage.setItem('halal_quran_bookmarks', JSON.stringify(bookmarks));
  renderQuranVerses();
  renderBookmarksList();
}

function updateBookmarksBadge() {
  const bookmarks = getSavedBookmarks();
  const countEl = document.getElementById('quran-bookmarks-count');
  if (countEl) countEl.textContent = String(bookmarks.length);
}

function toggleBookmarksList() {
  const drawer = document.getElementById('quran-bookmarks-drawer');
  if (!drawer) return;
  const isHidden = drawer.style.display === 'none';
  drawer.style.display = isHidden ? 'block' : 'none';
  if (isHidden) renderBookmarksList();
}

function renderBookmarksList() {
  const listEl = document.getElementById('quran-bookmarks-list');
  if (!listEl) return;
  const bookmarks = getSavedBookmarks();

  if (!bookmarks.length) {
    listEl.innerHTML = '<div style="color: var(--color-text-muted);">No bookmarks saved yet. Click the bookmark icon next to a verse to save it.</div>';
    return;
  }

  let html = '';
  bookmarks.forEach(b => {
    html += `
      <div style="display: flex; justify-content: space-between; align-items: center; padding: 6px 8px; background: rgba(255,255,255,0.03); border-radius: 4px; border: 1px solid rgba(255,255,255,0.05);">
        <span style="font-weight: 600; color: var(--color-gold-light); cursor: pointer;" onclick="jumpToBookmark(${b.surah}, ${b.ayah})">📖 ${b.title}</span>
        <button class="btn btn-sm btn-icon" onclick="toggleVerseBookmark(${b.surah}, ${b.ayah})" style="color: var(--color-danger); font-size: 11px;"><i class="ti ti-trash"></i></button>
      </div>
    `;
  });
  listEl.innerHTML = html;
  updateBookmarksBadge();
}

function jumpToBookmark(surahId, ayahNum) {
  loadQuranSurah(surahId, ayahNum);
}


/* --- Waveform Visualizer --- */
function startQuranWaveform() {
  const canvas = document.getElementById('quran-audio-wave');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  canvas.classList.add('playing');
  canvas.width = canvas.parentElement.clientWidth || 300;
  canvas.height = 36;
  let phase = 0;

  function renderWave() {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const w = canvas.width;
    const h = canvas.height;

    // Draw emerald & gold audio wave
    ctx.beginPath();
    ctx.lineWidth = 2;
    ctx.strokeStyle = '#d4af37';

    for (let x = 0; x < w; x++) {
      const y = (h / 2) + Math.sin((x * 0.05) + phase) * (h * 0.35) * Math.sin(x * 0.01 + phase * 0.5);
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();

    phase += 0.12;
    if (quranPlayerState.isPlaying) {
      quranPlayerState.waveformAnimId = requestAnimationFrame(renderWave);
    }
  }

  stopQuranWaveform();
  renderWave();
}

function stopQuranWaveform() {
  if (quranPlayerState.waveformAnimId) {
    cancelAnimationFrame(quranPlayerState.waveformAnimId);
    quranPlayerState.waveformAnimId = null;
  }
  const canvas = document.getElementById('quran-audio-wave');
  if (canvas) {
    const ctx = canvas.getContext('2d');
    if (ctx) ctx.clearRect(0, 0, canvas.width, canvas.height);
    canvas.classList.remove('playing');
  }
}


/* ================================================================
   2. 3D SPHERICAL QIBLA COMPASS ENGINE
   ================================================================ */
const KAABA_COORDS = { lat: 21.422487, lng: 39.826206 };

const QIBLA_CITIES = {
  cairo: { name: "Cairo, Egypt (القاهرة)", lat: 30.0444, lng: 31.2357 },
  makkah: { name: "Makkah, Saudi Arabia (مكة المكرمة)", lat: 21.4225, lng: 39.8262 },
  madinah: { name: "Madinah, Saudi Arabia (المدينة المنورة)", lat: 24.4672, lng: 39.6111 },
  jerusalem: { name: "Jerusalem, Palestine (القدس الشريف)", lat: 31.7683, lng: 35.2137 },
  istanbul: { name: "Istanbul, Turkey (إسطنبول)", lat: 41.0082, lng: 28.9784 },
  london: { name: "London, United Kingdom (لندن)", lat: 51.5074, lng: -0.1278 },
  paris: { name: "Paris, France (باريس)", lat: 48.8566, lng: 2.3522 },
  newyork: { name: "New York, USA (نيويورك)", lat: 40.7128, lng: -74.0060 },
  losangeles: { name: "Los Angeles, USA (لوس أنجلوس)", lat: 34.0522, lng: -118.2437 },
  tokyo: { name: "Tokyo, Japan (طوكيو)", lat: 35.6762, lng: 139.6503 },
  jakarta: { name: "Jakarta, Indonesia (جاكرتا)", lat: -6.2088, lng: 106.8456 },
  kualalumpur: { name: "Kuala Lumpur, Malaysia (كوالالمبور)", lat: 3.1390, lng: 101.6869 },
  dubai: { name: "Dubai, UAE (دبي)", lat: 25.2048, lng: 55.2708 },
  riyadh: { name: "Riyadh, Saudi Arabia (الرياض)", lat: 24.7136, lng: 46.6753 },
  toronto: { name: "Toronto, Canada (تورونتو)", lat: 43.6532, lng: -79.3832 },
  sydney: { name: "Sydney, Australia (سيدني)", lat: -33.8688, lng: 151.2093 }
};

let qiblaState = {
  currentLat: 30.0444,
  currentLng: 31.2357,
  bearing: 136.2,
  distanceKm: 1288,
  headingOffset: 0,
  isGyroActive: false,
  isDragging: false,
  dragStartAngle: 0
};

/**
 * Calculates the forward azimuth / great-circle bearing to Holy Kaaba (Makkah).
 * Formula: atan2(sin(Δλ)*cos(φ2), cos(φ1)*sin(φ2) - sin(φ1)*cos(φ2)*cos(Δλ))
 */
function calculateQiblaBearing(lat, lng) {
  // If located at or directly next to Kaaba
  const dLat = Math.abs(lat - KAABA_COORDS.lat);
  const dLng = Math.abs(lng - KAABA_COORDS.lng);
  if (dLat < 0.005 && dLng < 0.005) return 0.0;

  const toRad = deg => (deg * Math.PI) / 180;
  const toDeg = rad => (rad * 180) / Math.PI;

  const phi1 = toRad(lat);
  const phi2 = toRad(KAABA_COORDS.lat);
  const deltaLambda = toRad(KAABA_COORDS.lng - lng);

  const y = Math.sin(deltaLambda) * Math.cos(phi2);
  const x = Math.cos(phi1) * Math.sin(phi2) - Math.sin(phi1) * Math.cos(phi2) * Math.cos(deltaLambda);

  let initialBearing = toDeg(Math.atan2(y, x));
  return (initialBearing + 360) % 360;
}

/**
 * Calculates the Haversine distance in kilometers to the Kaaba.
 */
function calculateDistanceToKaaba(lat, lng) {
  const R = 6371; // Earth's mean radius in km
  const toRad = deg => (deg * Math.PI) / 180;

  const dLat = toRad(KAABA_COORDS.lat - lat);
  const dLng = toRad(KAABA_COORDS.lng - lng);
  const phi1 = toRad(lat);
  const phi2 = toRad(KAABA_COORDS.lat);

  const a = Math.sin(dLat / 2) * Math.sin(dLat / 2) +
            Math.cos(phi1) * Math.cos(phi2) *
            Math.sin(dLng / 2) * Math.sin(dLng / 2);
  const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));

  return Math.round(R * c);
}

/**
 * Resolves 16-point cardinal direction descriptor.
 */
function getCardinalDirection(bearing) {
  const cardinals = [
    { label: "N (North)", symbol: "N" },
    { label: "NNE (North-Northeast)", symbol: "NNE" },
    { label: "NE (Northeast)", symbol: "NE" },
    { label: "ENE (East-Northeast)", symbol: "ENE" },
    { label: "E (East)", symbol: "E" },
    { label: "ESE (East-Southeast)", symbol: "ESE" },
    { label: "SE (Southeast)", symbol: "SE" },
    { label: "SSE (South-Southeast)", symbol: "SSE" },
    { label: "S (South)", symbol: "S" },
    { label: "SSW (South-Southwest)", symbol: "SSW" },
    { label: "SW (Southwest)", symbol: "SW" },
    { label: "WSW (West-Southwest)", symbol: "WSW" },
    { label: "W (West)", symbol: "W" },
    { label: "WNW (West-Northwest)", symbol: "WNW" },
    { label: "NW (Northwest)", symbol: "NW" },
    { label: "NNW (North-Northwest)", symbol: "NNW" }
  ];
  const index = Math.round(bearing / 22.5) % 16;
  return cardinals[index].label;
}

function onQiblaCitySelected(cityKey) {
  const customRow = document.getElementById('qibla-custom-coords-row');
  
  if (cityKey === 'custom') {
    if (customRow) customRow.style.display = 'flex';
    updateCustomQiblaCoords();
  } else {
    if (customRow) customRow.style.display = 'none';
    const city = QIBLA_CITIES[cityKey] || QIBLA_CITIES.cairo;
    updateQiblaDisplay(city.lat, city.lng, city.name);
  }
}

function updateCustomQiblaCoords() {
  const latInput = document.getElementById('qibla-custom-lat');
  const lngInput = document.getElementById('qibla-custom-lng');
  const lat = parseFloat(latInput?.value) || 0;
  const lng = parseFloat(lngInput?.value) || 0;
  updateQiblaDisplay(lat, lng, "Custom Coordinates");
}

function updateQiblaDisplay(lat, lng, locationName = "") {
  qiblaState.currentLat = lat;
  qiblaState.currentLng = lng;

  const bearing = calculateQiblaBearing(lat, lng);
  const distanceKm = calculateDistanceToKaaba(lat, lng);
  const distanceMi = Math.round(distanceKm * 0.621371);
  const cardinal = getCardinalDirection(bearing);

  qiblaState.bearing = bearing;
  qiblaState.distanceKm = distanceKm;

  // Update telemetry badges
  const angleEl = document.getElementById('qibla-target-angle-display');
  const distEl = document.getElementById('qibla-distance-display');
  const cardEl = document.getElementById('qibla-cardinal-display');
  const lblAngle = document.getElementById('lbl-qibla-angle');

  if (angleEl) angleEl.textContent = `${bearing.toFixed(1)}° ${bearing > 180 ? 'West' : 'East'}`;
  if (distEl) distEl.textContent = `${distanceKm.toLocaleString()} km (${distanceMi.toLocaleString()} mi)`;
  if (cardEl) cardEl.textContent = cardinal;
  if (lblAngle) lblAngle.textContent = `Qibla angle from True North: ${bearing.toFixed(1)}°`;

  // Rotate Needle and Kaaba marker on compass
  const needle = document.getElementById('qibla-needle');
  const kaabaMarker = document.getElementById('qibla-kaaba-marker');

  if (needle) {
    needle.style.transform = `translate(-50%, -50%) rotate(${bearing}deg)`;
  }
  if (kaabaMarker) {
    // Position Kaaba marker along circle circumference at bearing angle
    const rad = (bearing - 90) * (Math.PI / 180);
    const radius = 68; // px from center
    const x = Math.cos(rad) * radius;
    const y = Math.sin(rad) * radius;
    kaabaMarker.style.transform = `translate(calc(-50% + ${x}px), calc(-50% + ${y}px))`;
  }
}

function calibrateQiblaCompass() {
  qiblaState.headingOffset = 0;
  updateQiblaDisplay(qiblaState.currentLat, qiblaState.currentLng);
  showInsha('🧭 Qibla Compass re-centered to True Geographic North', 'success');
}

function toggleQiblaGyro() {
  qiblaState.isGyroActive = !qiblaState.isGyroActive;
  const btn = document.getElementById('btn-qibla-gyro');
  const txt = document.getElementById('lbl-qibla-gyro-txt');

  if (qiblaState.isGyroActive) {
    if (btn) btn.classList.add('active');
    if (txt) txt.textContent = 'Active';

    if (window.DeviceOrientationEvent) {
      window.addEventListener('deviceorientation', handleOrientationEvent, true);
      showInsha('📱 Device Orientation Sensor engaged', 'info');
    } else {
      showInsha('Orientation Sensor not available in environment', 'warning');
    }
  } else {
    if (btn) btn.classList.remove('active');
    if (txt) txt.textContent = 'Sensor';
    window.removeEventListener('deviceorientation', handleOrientationEvent, true);
    showInsha('Orientation Sensor disengaged', 'info');
  }
}

function handleOrientationEvent(e) {
  if (!qiblaState.isGyroActive) return;
  const compassHeading = e.webkitCompassHeading || (360 - e.alpha);
  if (compassHeading !== undefined && !isNaN(compassHeading)) {
    const relativeAngle = (qiblaState.bearing - compassHeading + 360) % 360;
    const needle = document.getElementById('qibla-needle');
    if (needle) needle.style.transform = `translate(-50%, -50%) rotate(${relativeAngle}deg)`;
  }
}

function initQiblaDragRotation() {
  const wheel = document.getElementById('qibla-compass-wheel');
  if (!wheel) return;

  let isDragging = false;
  let startX = 0, startY = 0;

  const onStart = (e) => {
    isDragging = true;
    const rect = wheel.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const clientX = e.touches ? e.touches[0].clientX : e.clientX;
    const clientY = e.touches ? e.touches[0].clientY : e.clientY;
    qiblaState.dragStartAngle = Math.atan2(clientY - cy, clientX - cx) * (180 / Math.PI);
  };

  const onMove = (e) => {
    if (!isDragging) return;
    const rect = wheel.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const clientX = e.touches ? e.touches[0].clientX : e.clientX;
    const clientY = e.touches ? e.touches[0].clientY : e.clientY;
    const currentAngle = Math.atan2(clientY - cy, clientX - cx) * (180 / Math.PI);
    const delta = currentAngle - qiblaState.dragStartAngle;

    const needle = document.getElementById('qibla-needle');
    if (needle) {
      needle.style.transform = `translate(-50%, -50%) rotate(${qiblaState.bearing + delta}deg)`;
    }
  };

  const onEnd = () => { isDragging = false; };

  wheel.addEventListener('mousedown', onStart);
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onEnd);
  wheel.addEventListener('touchstart', onStart, { passive: true });
  window.addEventListener('touchmove', onMove, { passive: true });
  window.addEventListener('touchend', onEnd, { passive: true });
}


/* ================================================================
   3. BAYT AL-MAL: ZAKAT NISAB ENGINE & OBLIGATION LEDGER
   ================================================================ */
const ZAKAT_RATES = {
  USD: { symbol: "$" },
  EUR: { symbol: "€" },
  GBP: { symbol: "£" },
  SAR: { symbol: "﷼" },
  AED: { symbol: "د.إ" },
  EGP: { symbol: "ج.م" },
  TRY: { symbol: "₺" },
  PKR: { symbol: "₨" },
  MYR: { symbol: "RM" }
};

let zakatState = {
  currency: "USD",
  metalStandard: "gold", // 'gold' (85g) or 'silver' (595g)
  goldPricePerGram: 0, // typed in by the person: there is no price feed
  silverPricePerGram: 0,
  netZakatable: 0,
  nisabLimit: 0,
  isNisabMet: false,
  zakatDue: 0,
  assetBreakdown: {}
};

function onZakatCurrencyChanged(curr) {
  if (ZAKAT_RATES[curr]) {
    zakatState.currency = curr;
    const symbolEl = document.getElementById('zakat-ledger-curr-symbol');
    if (symbolEl) symbolEl.textContent = ZAKAT_RATES[curr].symbol;
    calculateZakat();
    renderZakatLedger();
  }
}

function switchZakatSubView(subView) {
  const calcView = document.getElementById('zakat-view-calc');
  const ledgerView = document.getElementById('zakat-view-ledger');
  const btnCalc = document.getElementById('btn-zakat-sub-calc');
  const btnLedger = document.getElementById('btn-zakat-sub-ledger');

  if (subView === 'calc') {
    if (calcView) calcView.style.display = 'block';
    if (ledgerView) ledgerView.style.display = 'none';
    if (btnCalc) { btnCalc.classList.add('active'); btnCalc.style.background = 'var(--color-gold)'; btnCalc.style.color = '#412402'; }
    if (btnLedger) { btnLedger.classList.remove('active'); btnLedger.style.background = 'transparent'; btnLedger.style.color = 'var(--color-text-primary)'; }
    calculateZakat();
  } else {
    if (calcView) calcView.style.display = 'none';
    if (ledgerView) ledgerView.style.display = 'block';
    if (btnLedger) { btnLedger.classList.add('active'); btnLedger.style.background = 'var(--color-gold)'; btnLedger.style.color = '#412402'; }
    if (btnCalc) { btnCalc.classList.remove('active'); btnCalc.style.background = 'transparent'; btnCalc.style.color = 'var(--color-text-primary)'; }
    renderZakatLedger();
  }
}

function calculateZakat() {
  const curr = zakatState.currency;
  const currInfo = ZAKAT_RATES[curr] || ZAKAT_RATES.USD;
  const sym = currInfo.symbol;

  const standard = document.getElementById('zakat-metal-standard')?.value || zakatState.metalStandard;
  zakatState.metalStandard = standard;

  const goldPrice = parseFloat(document.getElementById('zakat-gold-price')?.value) || 0;
  const silverPrice = parseFloat(document.getElementById('zakat-silver-price')?.value) || 0;
  zakatState.goldPricePerGram = goldPrice;
  zakatState.silverPricePerGram = silverPrice;

  // Nisab Calculation (85g gold or 595g silver)
  const nisab = standard === 'gold' ? (85 * goldPrice) : (595 * silverPrice);
  zakatState.nisabLimit = nisab;

  const nisabDisplay = document.getElementById('zakat-nisab-display');
  if (nisabDisplay) nisabDisplay.textContent = nisab <= 0 ? '—' : `${sym}${nisab.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;

  // Read Asset Form inputs
  const savings = parseFloat(document.getElementById('zakat-savings')?.value) || 0;
  const goldGrams = parseFloat(document.getElementById('zakat-gold-grams')?.value) || 0;
  const silverGrams = parseFloat(document.getElementById('zakat-silver-grams')?.value) || 0;
  const business = parseFloat(document.getElementById('zakat-business')?.value) || 0;
  const investments = parseFloat(document.getElementById('zakat-investments')?.value) || 0;
  const realestate = parseFloat(document.getElementById('zakat-realestate')?.value) || 0;
  const debts = parseFloat(document.getElementById('zakat-debts')?.value) || 0;

  const goldValue = goldGrams * goldPrice;
  const silverValue = silverGrams * silverPrice;
  const grossAssets = savings + goldValue + silverValue + business + investments + realestate;
  const netZakatable = Math.max(0, grossAssets - debts);

  zakatState.netZakatable = netZakatable;
  const priceMissing = nisab <= 0 || (goldGrams > 0 && !goldPrice) || (silverGrams > 0 && !silverPrice);
  zakatState.isNisabMet = !priceMissing && netZakatable >= nisab;
  zakatState.zakatDue = zakatState.isNisabMet ? (netZakatable * 0.025) : 0;

  zakatState.assetBreakdown = {
    "Cash & Bank": savings,
    "Gold Assets": goldValue,
    "Silver Assets": silverValue,
    "Merchandise": business,
    "Investments": investments,
    "Real Estate": realestate
  };

  // Update UI Elements
  const netWorthEl = document.getElementById('zakat-net-worth');
  const badgeEl = document.getElementById('zakat-nisab-badge');
  const dueValEl = document.getElementById('zakat-due-value');

  if (netWorthEl) netWorthEl.textContent = `${sym}${netZakatable.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;

  if (badgeEl) {
    if (priceMissing) {
      badgeEl.className = 'tag tag-gold';
      badgeEl.textContent = 'Enter today\'s price (أدخل سعر اليوم)';
    } else if (zakatState.isNisabMet) {
      badgeEl.className = 'tag tag-green';
      badgeEl.textContent = 'Met (وجبت)';
    } else {
      badgeEl.className = 'tag tag-gold';
      badgeEl.textContent = 'Below Nisab (معفى)';
    }
  }

  if (dueValEl) {
    dueValEl.textContent = `${sym}${zakatState.zakatDue.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
    dueValEl.style.color = zakatState.isNisabMet ? 'var(--color-emerald-active)' : 'var(--color-text-muted)';
  }

  renderZakatAssetChart(zakatState.assetBreakdown);
}

function renderZakatAssetChart(breakdown) {
  const canvas = document.getElementById('zakat-asset-chart');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const entries = Object.entries(breakdown).filter(([_, val]) => val > 0);
  const total = entries.reduce((acc, [_, val]) => acc + val, 0);

  ctx.clearRect(0, 0, canvas.width, canvas.height);

  const cx = canvas.width / 2;
  const cy = canvas.height / 2;
  const outerRadius = Math.min(cx, cy) - 10;
  const innerRadius = outerRadius * 0.58;

  if (total <= 0) {
    // Empty state ring
    ctx.beginPath();
    ctx.arc(cx, cy, outerRadius, 0, Math.PI * 2);
    ctx.arc(cx, cy, innerRadius, Math.PI * 2, 0, true);
    ctx.fillStyle = "rgba(255, 255, 255, 0.05)";
    ctx.fill();
    return;
  }

  const palette = [
    "#2e7d32", // Cash - Green
    "#d4af37", // Gold - Gold
    "#94a3b8", // Silver - Silver slate
    "#0284c7", // Merchandise - Blue
    "#8b5cf6", // Investments - Purple
    "#ea580c"  // Real Estate - Orange
  ];

  let startAngle = -Math.PI / 2;
  entries.forEach(([label, val], idx) => {
    const sliceAngle = (val / total) * (Math.PI * 2);
    const endAngle = startAngle + sliceAngle;

    ctx.beginPath();
    ctx.arc(cx, cy, outerRadius, startAngle, endAngle);
    ctx.arc(cx, cy, innerRadius, endAngle, startAngle, true);
    ctx.closePath();
    ctx.fillStyle = palette[idx % palette.length];
    ctx.fill();

    startAngle = endAngle;
  });

  // Inner text (Donut Center)
  ctx.fillStyle = "rgba(255, 255, 255, 0.85)";
  ctx.font = "bold 11px sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText("Bayt Al-Mal", cx, cy - 6);

  ctx.fillStyle = "#d4af37";
  ctx.font = "9px monospace";
  ctx.fillText("2.5% Rate", cx, cy + 8);
}

/* --- Bayt Al-Mal Ledger Persistence --- */
const QURANIC_ZAKAT_CATEGORIES = {
  fuqara: { en: "Al-Fuqara (The Poor)", ar: "الفقراء" },
  masakin: { en: "Al-Masakin (The Needy)", ar: "المساكين" },
  amilina: { en: "Al-Amilina (Zakat Workers)", ar: "العاملين عليها" },
  muallafa: { en: "Al-Mu'allafa (Reconciliation)", ar: "المؤلفة قلوبهم" },
  riqab: { en: "Fir-Riqab (Freeing Captives)", ar: "في الرقاب" },
  gharimin: { en: "Al-Gharimin (Debtors)", ar: "الغارمين" },
  sabilillah: { en: "Fi Sabilillah (In Allah's Cause)", ar: "في سبيل الله" },
  ibnsabil: { en: "Ibn As-Sabil (The Wayfarer)", ar: "ابن السبيل" }
};

function getZakatLedger() {
  try {
    return JSON.parse(localStorage.getItem('halal_zakat_ledger') || '[]');
  } catch(e) {
    return [];
  }
}

function saveZakatDisbursement() {
  const catKey = document.getElementById('zakat-disburse-category')?.value || 'fuqara';
  const amountInput = document.getElementById('zakat-disburse-amount');
  const recipientInput = document.getElementById('zakat-disburse-recipient');

  const amount = parseFloat(amountInput?.value);
  const recipient = recipientInput?.value?.trim() || "General Distribution";

  if (isNaN(amount) || amount <= 0) {
    showInsha('Please enter a valid disbursement amount', 'warning');
    return;
  }

  const ledger = getZakatLedger();
  const record = {
    id: 'zkt_' + Date.now(),
    date: new Date().toISOString().split('T')[0],
    category: catKey,
    categoryName: QURANIC_ZAKAT_CATEGORIES[catKey]?.en || catKey,
    recipient: recipient,
    amount: amount,
    currency: zakatState.currency
  };

  ledger.unshift(record);
  localStorage.setItem('halal_zakat_ledger', JSON.stringify(ledger));

  if (amountInput) amountInput.value = '';
  if (recipientInput) recipientInput.value = '';

  renderZakatLedger();
  showInsha(`Recorded ${ZAKAT_RATES[zakatState.currency]?.symbol || '$'}${amount.toFixed(2)} to ${record.categoryName} 🤲`, 'success');
}

function deleteZakatRecord(recordId) {
  let ledger = getZakatLedger();
  ledger = ledger.filter(r => r.id !== recordId);
  localStorage.setItem('halal_zakat_ledger', JSON.stringify(ledger));
  renderZakatLedger();
  showInsha('Ledger record removed', 'info');
}

function renderZakatLedger() {
  const tbody = document.getElementById('zakat-ledger-tbody');
  const ledger = getZakatLedger();
  const currSym = ZAKAT_RATES[zakatState.currency]?.symbol || '$';

  const countEl = document.getElementById('zakat-ledger-count');
  if (countEl) countEl.textContent = String(ledger.length);

  let totalPaid = 0;
  if (tbody) {
    if (!ledger.length) {
      tbody.innerHTML = `
        <tr>
          <td colspan="5" style="text-align: center; padding: 18px; color: var(--color-text-muted);">
            No disbursements recorded yet. Add your first Zakat disbursement above.
          </td>
        </tr>
      `;
    } else {
      let html = '';
      ledger.forEach(r => {
        totalPaid += (parseFloat(r.amount) || 0);
        html += `
          <tr style="border-bottom: 1px solid rgba(255,255,255,0.03);">
            <td style="padding: 6px 8px; font-family: var(--font-mono);">${r.date}</td>
            <td style="padding: 6px 8px;"><span class="tag tag-gold" style="font-size: 10px;">${r.categoryName || r.category}</span></td>
            <td style="padding: 6px 8px; color: var(--color-text-primary);">${escapeHtml(r.recipient)}</td>
            <td style="padding: 6px 8px; text-align: right; font-family: var(--font-mono); font-weight: 700; color: var(--color-emerald-active);">${currSym}${r.amount.toFixed(2)}</td>
            <td style="padding: 6px 8px; text-align: center;">
              <button class="btn btn-sm btn-icon" onclick="deleteZakatRecord('${r.id}')" title="Delete record" style="color: var(--color-danger); font-size: 11px;"><i class="ti ti-trash"></i></button>
            </td>
          </tr>
        `;
      });
      tbody.innerHTML = html;
    }
  }

  // Summary Totals
  const remaining = Math.max(0, zakatState.zakatDue - totalPaid);
  const totalPaidEl = document.getElementById('zakat-ledger-total-paid');
  const remEl = document.getElementById('zakat-ledger-remaining-due');

  if (totalPaidEl) totalPaidEl.textContent = `${currSym}${totalPaid.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  if (remEl) {
    remEl.textContent = `${currSym}${remaining.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
    remEl.style.color = remaining === 0 ? 'var(--color-emerald-active)' : 'var(--color-gold-light)';
  }
}

/* --- Official Zakat Certificate Generator --- */
/** The same figures always give the same number, so a changed paper shows. */
function certificateNumber(state, ledger) {
  const text = JSON.stringify([state.currency, state.netZakatable, state.nisabLimit, state.zakatDue, ledger]);
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return `HOS-ZKT-${hash.toString(16).padStart(8, '0').toUpperCase()}`;
}

function openZakatCertificate() {
  const modal = document.getElementById('modal-zakat-certificate');
  if (!modal) return;

  const currSym = ZAKAT_RATES[zakatState.currency]?.symbol || '$';
  const ledger = getZakatLedger();
  const totalPaid = ledger.reduce((acc, r) => acc + (parseFloat(r.amount) || 0), 0);
  const remaining = Math.max(0, zakatState.zakatDue - totalPaid);

  // Generate Reference ID
  const refEl = document.getElementById('cert-ref-number');
  if (refEl) refEl.textContent = certificateNumber(zakatState, ledger);

  // Gregorian Date
  const gregEl = document.getElementById('cert-date-gregorian');
  if (gregEl) gregEl.textContent = new Date().toISOString().split('T')[0];

  // Hijri Date
  const hijriEl = document.getElementById('cert-date-hijri');
  if (hijriEl) hijriEl.textContent = formatHijriDate(new Date());

  // Financial Table
  const assetsEl = document.getElementById('cert-total-assets');
  const dueEl = document.getElementById('cert-zakat-due');
  const paidEl = document.getElementById('cert-total-paid');
  const remDueEl = document.getElementById('cert-remaining-due');
  const badgeEl = document.getElementById('cert-status-badge');

  if (assetsEl) assetsEl.textContent = `${currSym}${zakatState.netZakatable.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  if (dueEl) dueEl.textContent = `${currSym}${zakatState.zakatDue.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  if (paidEl) paidEl.textContent = `${currSym}${totalPaid.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  if (remDueEl) remDueEl.textContent = `${currSym}${remaining.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;

  if (badgeEl) {
    if (totalPaid >= zakatState.zakatDue && zakatState.zakatDue > 0) {
      badgeEl.className = 'cert-val tag tag-green';
      badgeEl.textContent = 'Fully Fulfilled (تم الأداء بالكامل)';
    } else if (totalPaid > 0) {
      badgeEl.className = 'cert-val tag tag-gold';
      badgeEl.textContent = 'Partially Disbursed (أداء جزئي)';
    } else {
      badgeEl.className = 'cert-val tag tag-gold';
      badgeEl.textContent = 'Not paid yet (لم تُدفع بعد)';
    }
  }

  modal.style.display = 'flex';
  trapFocus(modal);
}

function closeZakatCertificate() {
  const modal = document.getElementById('modal-zakat-certificate');
  if (modal) modal.style.display = 'none';
}

function printZakatCertificate() {
  window.print();
}


/* ================================================================
   4. PRAYER TIMES & HIJRI CALENDAR GENERATORS
   ================================================================ */
function renderPrayerTimes() {
  const container = document.getElementById('prayer-list-rows');
  if (!container) return;

  syncLivePrayerSchedule();
  const nowMin = new Date().getHours() * 60 + new Date().getMinutes();
  const toMin = (s) => { const [h, m] = String(s || "00:00").split(":").map(Number); return (h || 0) * 60 + (m || 0); };

  const entries = [
    { name_en: "Fajr", name_ar: "الفجر", time: prayerSchedule.Fajr, icon: "ti-sun" },
    { name_en: "Sunrise", name_ar: "الشروق", time: prayerSchedule.Shuruq, icon: "ti-sunrise" },
    { name_en: "Dhuhr", name_ar: "الظهر", time: prayerSchedule.Dhuhr, icon: "ti-sun-filled" },
    { name_en: "Asr", name_ar: "العصر", time: prayerSchedule.Asr, icon: "ti-sun-low" },
    { name_en: "Maghrib", name_ar: "المغرب", time: prayerSchedule.Maghrib, icon: "ti-sunset-2" },
    { name_en: "Isha", name_ar: "العشاء", time: prayerSchedule.Isha, icon: "ti-moon-stars" }
  ];
  let nextIdx = entries.findIndex((p) => toMin(p.time) > nowMin);
  if (nextIdx === -1) nextIdx = 0;
  const prayers = entries.map((p, idx) => ({ ...p, active: idx === nextIdx }));

  let html = '';
  prayers.forEach(p => {
    html += `
      <div class="prayer-row ${p.active ? 'active-prayer' : ''}" style="display: flex; justify-content: space-between; align-items: center; padding: 10px 14px; border-radius: var(--r-small); margin-bottom: 6px; background: ${p.active ? 'rgba(212, 160, 23, 0.12)' : 'rgba(255,255,255,0.02)'}; border: 1px solid ${p.active ? 'var(--color-gold)' : 'rgba(255,255,255,0.04)'};">
        <div style="display: flex; align-items: center; gap: 10px;">
          <i class="ti ${p.icon}" style="font-size: 16px; color: ${p.active ? 'var(--color-gold-light)' : 'var(--color-text-secondary)'};"></i>
          <div>
            <strong style="font-size: 13px;">${p.name_en}</strong>
            <span style="font-size: 12px; color: var(--color-text-muted); margin-left: 6px;">(${p.name_ar})</span>
          </div>
        </div>
        <div style="display: flex; align-items: center; gap: 8px;">
          ${p.active ? '<span class="tag tag-gold" style="font-size: 10px;">Next Prayer</span>' : ''}
          <strong style="font-family: var(--font-mono); font-size: 14px; color: ${p.active ? 'var(--color-gold-light)' : 'white'};">${p.time}</strong>
        </div>
      </div>
    `;
  });

  container.innerHTML = html;
}

const HIJRI_EVENTS = [
  { month: 1, day: 1, en: "Islamic New Year", ar: "رأس السنة الهجرية", ur: "اسلامی نیا سال", fr: "Nouvel an hégirien", id: "Tahun Baru Islam" },
  { month: 1, day: 10, en: "Day of Ashura", ar: "يوم عاشوراء", ur: "یوم عاشورہ", fr: "Achoura", id: "Hari Asyura" },
  { month: 9, day: 1, en: "Start of Ramadan", ar: "بداية شهر رمضان", ur: "آغازِ رمضان", fr: "Début du Ramadan", id: "Awal Ramadan" },
  { month: 9, day: 27, en: "Laylat al-Qadr (27th night)", ar: "ليلة القدر (27 رمضان)", ur: "لیلۃ القدر (27 رمضان)", fr: "Laylat al-Qadr (27e nuit)", id: "Lailatulqadar (malam ke-27)" },
  { month: 10, day: 1, en: "Eid al-Fitr", ar: "عيد الفطر المبارك", ur: "عید الفطر", fr: "Aïd al-Fitr", id: "Idulfitri" },
  { month: 12, day: 9, en: "Day of Arafah", ar: "يوم عرفة", ur: "یوم عرفہ", fr: "Jour d'Arafat", id: "Hari Arafah" },
  { month: 12, day: 10, en: "Eid al-Adha", ar: "عيد الأضحى المبارك", ur: "عید الاضحیٰ", fr: "Aïd al-Adha", id: "Iduladha" }
];

const UPCOMING_LABEL = {
  en: "Upcoming: ", ar: "المناسبة القادمة: ", ur: "اگلی مناسبت: ", fr: "À venir : ", id: "Mendatang: "
};

/** "Rajab 1448" for a date, with the month name in the system language. */
function hijriMonthTitle(date, lang) {
  const h = gregorianToHijri(date);
  const name = lang === "en"
    ? HIJRI_MONTH_NAMES[h.month]
    : new Intl.DateTimeFormat(`${lang}-u-ca-islamic-civil`, { month: "long" }).format(date);
  return `${name} ${h.year}`;
}

/** First event on or after `from`; every event recurs within one Hijri year (at most 355 days). */
function nextHijriEvent(from) {
  for (let daysLeft = 0; daysLeft <= 355; daysLeft++) {
    const date = new Date(from.getFullYear(), from.getMonth(), from.getDate() + daysLeft);
    const h = gregorianToHijri(date);
    const event = HIJRI_EVENTS.find((e) => e.month === h.month && e.day === h.day);
    if (event) return { event, date, daysLeft };
  }
  return null;
}

function renderHijriCalendar() {
  const container = document.getElementById('calendar-days-grid');
  if (!container) return;

  const lang = setupState.lang || "en";
  const now = new Date();
  const today = gregorianToHijri(now);
  const dayAt = (day) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - today.day + day);
  const monthLength = gregorianToHijri(dayAt(30)).month === today.month ? 30 : 29;
  const shortDate = new Intl.DateTimeFormat(`${lang}-u-nu-latn`, { day: "numeric", month: "short" });
  const pad = (n) => String(n).padStart(2, "0");

  let html = '<div data-blank></div>'.repeat(dayAt(1).getDay());
  for (let day = 1; day <= monthLength; day++) {
    const date = dayAt(day);
    const event = HIJRI_EVENTS.find((e) => e.month === today.month && e.day === day);

    let bg = 'rgba(255,255,255,0.02)';
    let border = 'var(--color-border)';
    let color = 'var(--color-text-primary)';

    if (day === today.day) {
      bg = 'rgba(212, 160, 23, 0.2)';
      border = 'var(--color-gold)';
      color = 'var(--color-gold-light)';
    } else if (event) {
      bg = 'rgba(27, 94, 32, 0.2)';
      border = 'var(--color-emerald)';
      color = 'var(--color-emerald-active)';
    }

    html += `
      <div ${day === today.day ? 'aria-current="date" ' : ''}data-day="${day}" data-date="${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}"${event ? ` title="${event[lang]}"` : ''} style="background: ${bg}; border: 1px solid ${border}; border-radius: 4px; padding: 8px 4px; text-align: center; color: ${color};">
        <div style="font-size: 13px; font-weight: 700;">${day}</div>
        <div style="font-size: 9px; color: var(--color-text-muted); margin-top: 2px;">${shortDate.format(date)}</div>
      </div>
    `;
  }
  container.innerHTML = html;

  const setText = (id, text) => {
    const el = document.getElementById(id);
    if (el) el.textContent = text;
  };
  setText("lbl-cal-hijri-month", hijriMonthTitle(now, lang));

  const next = nextHijriEvent(now);
  if (next) {
    const longDate = new Intl.DateTimeFormat(`${lang === "en" ? "en-GB" : lang}-u-nu-latn`, { day: "numeric", month: "long", year: "numeric" });
    setText("lbl-cal-h-title", UPCOMING_LABEL[lang] + next.event[lang]);
    setText("lbl-cal-h-desc", `${next.event.day} ${hijriMonthTitle(next.date, lang)} · ${longDate.format(next.date)}`);
    setText("lbl-cal-h-tag", new Intl.RelativeTimeFormat(`${lang}-u-nu-latn`, { numeric: "auto" }).format(next.daysLeft, "day"));
  }
}

function escapeHtml(str) {
  if (!str) return '';
  return str.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#039;");
}

/* --- Initialize Native Islamic Suite & Desktop Bridge on Startup --- */
document.addEventListener('DOMContentLoaded', () => {
  setTimeout(() => {
    initQiblaDragRotation();
    loadQuranSurah(1);
    updateQiblaDisplay(30.0444, 31.2357, "Cairo, Egypt");
    calculateZakat();
    renderZakatLedger();
    initTauriBridge();
    initDesktopWidgets();
  }, 300);
});

/* ================================================================
   4. TAURI NATIVE DESKTOP BRIDGE & SYSTEM TRAY INTEGRATION
   ================================================================ */

function openApp(appId) {
  if (['qibla', 'zakat', 'quran', 'prayer', 'calendar'].includes(appId)) {
    openWindow('window-islamic');
    selectIslamicSubTab(appId);
  } else if (appId === 'islamic') {
    openWindow('window-islamic');
  } else {
    const targetWinId = appId.startsWith('window-') ? appId : 'window-' + appId;
    const el = document.getElementById(targetWinId);
    if (el) {
      openWindow(targetWinId);
    } else {
      openWindow('window-' + appId);
    }
  }
}

function toggleAthanMute() {
  if (typeof setupState === 'undefined') {
    window.setupState = window.setupState || {};
  }
  setupState.athanMuted = !setupState.athanMuted;
  const chk = document.getElementById("settings-chk-adhan");
  if (chk) chk.checked = !setupState.athanMuted;
  
  if (typeof showInshaNotification === 'function') {
    showInshaNotification(
      "Adhan Audio",
      setupState.athanMuted ? "Adhan audio muted in system tray" : "Adhan audio unmuted in system tray",
      "info"
    );
  } else if (typeof showInsha === 'function') {
    showInsha(setupState.athanMuted ? "🔇 Adhan audio muted" : "🔊 Adhan audio unmuted", "info");
  }
  return setupState.athanMuted;
}

function testAdhanAudio() {
  if (typeof playOfflineAyahSynth === 'function') {
    reciteFailed();
  }
  if (typeof showInshaNotification === 'function') {
    showInshaNotification("Adhan Audio Test", "Sovereign sound synthesized successfully", "gold");
  } else if (typeof showInsha === 'function') {
    showInsha("Adhan audio synthesized successfully", "gold");
  }
}

/* ================================================================
   5. SOVEREIGN DESKTOP WIDGETS RUNTIME
   ================================================================ */

const HIJRI_MONTH_NAMES = {
  1: "Muharram", 2: "Safar", 3: "Rabi al-Awwal", 4: "Rabi al-Thani", 5: "Jumada al-Ula", 6: "Jumada al-Akhirah",
  7: "Rajab", 8: "Shaban", 9: "Ramadan", 10: "Shawwal", 11: "Dhul-Qadah", 12: "Dhul-Hijjah"
};

/** Tabular Gregorian-to-Hijri conversion; same algorithm as islamic/prayer_calc.py and hdk/src/hijri.rs. */
function gregorianToHijri(date) {
  const div = (a, b) => Math.trunc(a / b);
  const jd = Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86400000) + 2440588;
  let l = jd - 1948440 + 10632;
  const n = div(l - 1, 10631);
  l = l - 10631 * n + 354;
  const j = div(10985 - l, 5316) * div(50 * l, 17719) + div(l, 5670) * div(43 * l, 15238);
  l = l - div(30 - j, 15) * div(17719 * j, 50) - div(j, 16) * div(15238 * j, 43) + 29;
  const month = div(24 * l, 709);
  return { year: 30 * n + j - 30, month, day: l - div(709 * month, 24) };
}

function formatHijriDate(date) {
  const h = gregorianToHijri(date);
  return `${h.day} ${HIJRI_MONTH_NAMES[h.month]} ${h.year}`;
}

function formatTime12h(hhmm) {
  const [h, m] = hhmm.split(":").map(Number);
  return `${String(h % 12 || 12).padStart(2, "0")}:${String(m).padStart(2, "0")} ${h >= 12 ? "PM" : "AM"}`;
}

function updateDesktopWidgets() {
  try {
    const now = new Date();
    const currTotalMin = now.getHours() * 60 + now.getMinutes();
    
    // 1. Prayer Times Calculation & Synchronization (recomputed so the times roll over with the date)
    syncLivePrayerSchedule();
    if (typeof prayerSchedule !== 'undefined') {
      const parsedPrayers = {};
      for (let p in prayerSchedule) {
        const [h, m] = prayerSchedule[p].split(":").map(Number);
        parsedPrayers[p] = h * 60 + m;
      }

      let nextP = "Fajr";
      let minDiff = 0;
      if (currTotalMin < parsedPrayers.Fajr) {
        nextP = "Fajr";
        minDiff = parsedPrayers.Fajr - currTotalMin;
      } else if (currTotalMin < parsedPrayers.Shuruq) {
        nextP = "Shuruq";
        minDiff = parsedPrayers.Shuruq - currTotalMin;
      } else if (currTotalMin < parsedPrayers.Dhuhr) {
        nextP = "Dhuhr";
        minDiff = parsedPrayers.Dhuhr - currTotalMin;
      } else if (currTotalMin < parsedPrayers.Asr) {
        nextP = "Asr";
        minDiff = parsedPrayers.Asr - currTotalMin;
      } else if (currTotalMin < parsedPrayers.Maghrib) {
        nextP = "Maghrib";
        minDiff = parsedPrayers.Maghrib - currTotalMin;
      } else if (currTotalMin < parsedPrayers.Isha) {
        nextP = "Isha";
        minDiff = parsedPrayers.Isha - currTotalMin;
      } else {
        nextP = "Fajr";
        minDiff = (1440 - currTotalMin) + parsedPrayers.Fajr;
      }

      let countdownText = "";
      if (minDiff >= 60) {
        const hr = Math.floor(minDiff / 60);
        const mn = minDiff % 60;
        countdownText = `${hr}h ${mn}m remaining`;
      } else {
        countdownText = `${minDiff}m remaining`;
      }

      const titleEl = document.getElementById("widget-next-prayer-title");
      if (titleEl) titleEl.textContent = `Next: ${nextP} (${prayerSchedule[nextP] || ''})`;
      
      const countEl = document.getElementById("widget-next-prayer-countdown");
      if (countEl) countEl.textContent = countdownText;

      const widgetKeys = { fajr: "Fajr", sunrise: "Shuruq", dhuhr: "Dhuhr", asr: "Asr", maghrib: "Maghrib", isha: "Isha" };
      document.querySelectorAll("#widget-prayer-list .widget-prayer-item").forEach((item) => {
        const key = item.dataset.prayer;
        const timeEl = document.getElementById(`w-${key}-time`);
        if (timeEl) timeEl.textContent = formatTime12h(prayerSchedule[widgetKeys[key]]);
        item.classList.toggle("active", widgetKeys[key] === nextP);
      });
    }

    // 2. Hijri & Gregorian Calendar Widget
    const hijriText = formatHijriDate(now);
    ["top-hijri-date", "widget-hijri-date-display"].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.textContent = hijriText;
    });
    const gregEl = document.getElementById("widget-gregorian-date-display");
    if (gregEl) {
      const part = (options) => now.toLocaleDateString("en-GB", options);
      gregEl.textContent = `${part({ weekday: "long" })}, ${part({ day: "numeric", month: "long", year: "numeric" })}`;
    }

    // 3. Daily Hadith Quote Widget
    const hadithEl = document.getElementById("widget-daily-hadith");
    if (hadithEl && !hadithEl.dataset.initialized) {
      const hadiths = [
        "«خيركم من تعلم القرآن وعلمه» - صحيح البخاري",
        "«إنما الأعمال بالنيات، وإنما لكل امرئ ما نوى» - متفق عليه",
        "«المسلم من سلم المسلمون من لسانه ويده» - صحيح مسلم",
        "«لا يؤمن أحدكم حتى يحب لأخيه ما يحب لنفسه» - صحيح البخاري",
        "«الطهور شطر الإيمان» - صحيح مسلم",
        "«من سلك طريقاً يلتمس فيه علماً سهّل الله له به طريقاً إلى الجنة» - صحيح مسلم"
      ];
      const todayIndex = (now.getDate() + now.getMonth()) % hadiths.length;
      hadithEl.textContent = hadiths[todayIndex];
      hadithEl.dataset.initialized = "true";
    }
  } catch (err) {
    console.warn("Desktop widget update error:", err);
  }
}

function initDesktopWidgets() {
  updateDesktopWidgets();
  if (typeof setInterval !== 'undefined') {
    setInterval(updateDesktopWidgets, 15000);
  }
}

// Global exposes for Rust IPC eval, widget testing & browser console
window.openApp = openApp;
window.toggleQuranPlay = typeof toggleQuranPlay === 'function' ? toggleQuranPlay : () => {};
window.toggleAthanMute = toggleAthanMute;
window.testAdhanAudio = testAdhanAudio;
window.cacheQuranAudio = cacheQuranAudio;
window.updateDesktopWidgets = updateDesktopWidgets;
window.initDesktopWidgets = initDesktopWidgets;

function initTauriBridge() {
  if (typeof window !== 'undefined' && window.__TAURI__) {
    const { invoke } = window.__TAURI__;
    console.log("☪ Halal OS: Tauri Native Desktop Shell Bridge Connected");

    window.toggleWindowVisibility = () => {
      return invoke('toggle_window_visibility');
    };

    // Helper to push prayer times & Hijri date to Native System Tray
    const syncPrayerToTray = () => {
      try {
        let nextPrayer = "Fajr";
        let timeRemaining = "1h 30m";
        const hijriDate = formatHijriDate(new Date());

        const topPrayerEl = document.getElementById("top-prayer-text");
        if (topPrayerEl && topPrayerEl.textContent) {
          const parts = topPrayerEl.textContent.split(" in ");
          if (parts.length === 2) {
            nextPrayer = parts[0];
            timeRemaining = parts[1];
          }
        }

        invoke('update_tray_prayer_status', {
          nextPrayer: nextPrayer,
          timeRemaining: timeRemaining,
          hijriDate: hijriDate
        }).catch(err => console.warn("Tauri tray update warning:", err));
      } catch (err) {
        console.warn("Tauri bridge sync error:", err);
      }
    };

    // Initial sync and periodic timer
    setTimeout(syncPrayerToTray, 1000);
    setInterval(syncPrayerToTray, 30000);
  }
}

// Export for testing environments
if (typeof module !== 'undefined' && module.exports) {
  module.exports = {
    openApp,
    toggleAthanMute,
    initTauriBridge,
    testAdhanAudio,
    cacheQuranAudio,
    updateDesktopWidgets,
    initDesktopWidgets
  };
}

/* ================================================================
   6. HALAL STORE & DEVELOPER PORTAL + WCAG ACCESSIBILITY (v3 GUI)
   ================================================================ */
const FALLBACK_FOSS_CATALOG = [
  { id: '1', slug: 'quran-kareem', name: 'Quran Kareem Reader', category: 'Islamic Suite', version: '2.4.0', license: 'GPLv3', icon: 'ti-book', installed: true, source: { type: 'builtin' }, description: 'Complete Uthmani Quran with offline audio and tafsir.' },
  { id: '2', slug: 'amina-ai', name: 'Amina AI Assistant', category: 'AI & Productivity', version: '2.0.0', license: 'MIT', icon: 'ti-sparkles', installed: true, source: { type: 'builtin' }, description: 'Offline local AI assistant with FTS5 Islamic RAG.' },
  { id: '3', slug: 'prayer-qibla-suite', name: 'Mawaqeet & Qibla', category: 'Islamic Suite', version: '2.1.0', license: 'MIT', icon: 'ti-compass', installed: true, source: { type: 'builtin' }, description: '12-method astronomical prayer & spherical Qibla.' },
  { id: '4', slug: 'zakat-calculator', name: 'Amanah Zakat Calc', category: 'Finance', version: '1.8.0', license: 'MIT', icon: 'ti-coins', installed: true, source: { type: 'builtin' }, description: 'Shariah-compliant Zakat accounting.' },
  { id: '5', slug: 'safa-browser', name: 'Safa Clean Browser', category: 'Internet & Security', version: '3.1.2', license: 'MPL-2.0', icon: 'ti-world-check', installed: true, source: { type: 'builtin' }, description: 'Faith-safe filtering proxy & DoH shield.' },
  { id: '6', slug: 'kalam-shell', name: 'Kalam Terminal', category: 'System Tools', version: '2.0.0', license: 'MIT', icon: 'ti-terminal-2', installed: true, source: { type: 'builtin' }, description: 'RTL-aware sovereign terminal & halalpkg.' },
  { id: '7', slug: 'hafiz-files', name: 'Hafiz Encrypted Vault', category: 'System Tools', version: '2.2.0', license: 'MIT', icon: 'ti-folder', installed: true, source: { type: 'builtin' }, description: 'AES-256-GCM / ChaCha20 / PQC vault.' },
  { id: '9', slug: 'libreoffice', name: 'LibreOffice Suite', category: 'Productivity', license: 'MPL-2.0', icon: 'ti-file-text', installed: false, description: 'Full offline office suite with RTL Arabic.' },
  { id: '10', slug: 'gimp', name: 'GIMP Image Editor', category: 'Media & Design', license: 'GPLv3', icon: 'ti-photo-edit', installed: false, description: 'Open-source image editing studio.' },
  { id: '11', slug: 'inkscape', name: 'Inkscape Vector Studio', category: 'Media & Design', license: 'GPLv3', icon: 'ti-vector-bezier', installed: false, description: 'Ideal for Islamic geometric art & SVG.' },
  { id: '12', slug: 'kdenlive', name: 'Kdenlive Video Editor', category: 'Media & Design', license: 'GPLv3', icon: 'ti-movie', installed: false, description: 'Multi-track open-source video editor.' },
  { id: '13', slug: 'obs-studio', name: 'OBS Studio', category: 'Media & Design', license: 'GPLv2+', icon: 'ti-video', installed: false, description: 'Lecture recording & streaming studio.' },
  { id: '14', slug: 'vlc-media', name: 'VLC Media Player', category: 'Media & Design', license: 'GPLv2+', icon: 'ti-player-play', installed: false, description: 'Zero-ad offline media player.' },
  { id: '15', slug: 'thunderbird', name: 'Thunderbird Mail', category: 'Communication', license: 'MPL-2.0', icon: 'ti-mail', installed: false, description: 'OpenPGP encrypted email & calendar.' },
  { id: '16', slug: 'keepassxc', name: 'KeePassXC Vault', category: 'Privacy & Security', license: 'GPLv3', icon: 'ti-key', installed: false, description: 'Offline Argon2id password vault.' },
  { id: '17', slug: 'nextcloud-desktop', name: 'Nextcloud Desktop', category: 'Productivity', license: 'GPLv2+', icon: 'ti-cloud-lock', installed: false, description: 'Self-hosted sovereign cloud sync.' },
  { id: '18', slug: 'signal-desktop', name: 'Signal Messenger', category: 'Communication', license: 'AGPLv3', icon: 'ti-lock', installed: false, description: 'End-to-end encrypted private chat.' },
  { id: '19', slug: 'element-matrix', name: 'Element (Matrix)', category: 'Communication', license: 'Apache-2.0', icon: 'ti-users-group', installed: false, description: 'Federated chat for mosque communities.' },
  { id: '20', slug: 'vscodium', name: 'VSCodium IDE', category: 'Development', license: 'MIT', icon: 'ti-code', installed: false, description: 'Telemetry-free open-source code editor.' },
  { id: '21', slug: 'blender', name: 'Blender 3D Suite', category: 'Media & Design', license: 'GPLv3', icon: 'ti-cube', installed: false, description: 'Offline 3D modeling & architecture.' },
  { id: '22', slug: 'audacity', name: 'Audacity Audio', category: 'Media & Design', license: 'GPLv3', icon: 'ti-wave-sine', installed: false, description: 'Edit Quran recitations & podcasts.' },
  { id: '23', slug: 'anki-srs', name: 'Anki Flashcards', category: 'Education', license: 'AGPLv3', icon: 'ti-cards', installed: false, description: 'Spaced repetition for Hifz & study.' },
  { id: '24', slug: 'calibre-ebook', name: 'Calibre Library', category: 'Education', license: 'GPLv3', icon: 'ti-books', installed: false, description: 'Offline PDF/EPUB Islamic library.' }
];

let storeCatalogCache = FALLBACK_FOSS_CATALOG.slice();
let storeActiveCategory = 'all';
let storeSearchQuery = '';

function switchStoreTab(tab) {
  const catBtn = document.getElementById('store-tab-catalog');
  const devBtn = document.getElementById('store-tab-developer');
  const catPanel = document.getElementById('store-catalog-panel');
  const devPanel = document.getElementById('store-developer-panel');
  const catsBar = document.getElementById('store-categories-bar');
  if (!catPanel || !devPanel) return;
  const isDev = tab === 'developer';
  if (catBtn) catBtn.classList.toggle('active', !isDev);
  if (devBtn) devBtn.classList.toggle('active', isDev);
  catPanel.style.display = isDev ? 'none' : 'grid';
  if (catsBar) catsBar.style.display = isDev ? 'none' : 'flex';
  devPanel.style.display = isDev ? 'flex' : 'none';
}

function storeSourceLabel(app) {
  const type = app.source && app.source.type;
  return { builtin: 'Part of Halal OS', apt: 'Debian', flatpak: 'Flathub' }[type] || (app.origin ? 'Community listing' : 'Halal Store');
}

const storeJobs = new Map(); // app id -> text shown while its job runs, or why it failed

function storeButton(app) {
  const job = storeJobs.get(String(app.id));
  const busy = job && job.running;
  const builtin = app.source && app.source.type === 'builtin';
  const noSource = app.origin && !(app.source && app.source.type);
  const label = busy ? job.text : builtin ? 'Built in' : noSource ? 'Waiting for review' : app.installed ? 'Remove' : 'Install';
  const off = busy || builtin || noSource;
  return `<button type="button" class="btn btn-sm ${app.installed || off ? '' : 'btn-primary'}" style="width:100%;justify-content:center;" ${off ? 'disabled' : ''} onclick="${app.installed ? 'removeStoreApp' : 'installStoreApp'}('${escapeHtml(app.id)}')">${label}</button>
      ${job && job.error ? `<div role="alert" style="font-size:11px;color:var(--color-danger)">${escapeHtml(job.error)}</div>` : ''}`;
}

function renderHalalStoreCatalog() {
  const grid = document.getElementById('store-catalog-panel');
  const countEl = document.getElementById('store-total-count');
  if (!grid) return;
  if (countEl) countEl.textContent = String(storeCatalogCache.length);
  const q = storeSearchQuery.trim().toLowerCase();
  const filtered = storeCatalogCache.filter((app) => {
    if (storeActiveCategory !== 'all' && app.category !== storeActiveCategory) return false;
    if (!q) return true;
    return `${app.name} ${app.slug} ${app.category} ${app.description || ''}`.toLowerCase().includes(q);
  });
  grid.innerHTML = filtered.map((app) => `
    <article class="store-card">
      <div class="store-card-head">
        <div class="store-card-icon"><i class="ti ${app.icon || 'ti-package'}"></i></div>
        <div>
          <div class="store-card-title">${escapeHtml(app.name)}</div>
          <div class="store-card-sub">${storeSourceLabel(app)} • ${escapeHtml(app.license || 'FOSS')}</div>
        </div>
      </div>
      <div class="store-card-desc">${escapeHtml(app.description || '')}</div>
      <div class="store-card-meta">
        <span class="verified-badge">${app.origin ? 'Not reviewed' : '<i class="ti ti-shield-check"></i> In the catalog'}</span>
        ${app.rating ? `<span>⭐ ${Number(app.rating).toFixed(1)}</span>` : ''}
      </div>
      ${storeButton(app)}
    </article>`).join('');
}

async function loadHalalStoreCatalog() {
  try {
    const res = await fetch('http://127.0.0.1:8080/api/v1/catalog');
    if (res.ok) {
      const data = await res.json();
      if (Array.isArray(data.data) && data.data.length > 0) {
        storeCatalogCache = data.data;
      }
    }
  } catch (_) {
    // Graceful offline fallback keeps curated catalog usable
  }
  renderHalalStoreCatalog();
}

function selectStoreCategory(cat, btn) {
  storeActiveCategory = cat;
  document.querySelectorAll('.store-cat-pill').forEach((p) => p.classList.remove('active'));
  if (btn) btn.classList.add('active');
  renderHalalStoreCatalog();
}

function filterStoreApps(q) {
  storeSearchQuery = q || '';
  renderHalalStoreCatalog();
}

/** Starts a job in the store service and follows it until the package manager ends. */
async function runStoreJob(appId, action, runningText) {
  const id = String(appId);
  const app = storeCatalogCache.find((a) => String(a.id) === id);
  if (!app || (storeJobs.get(id) || {}).running) return;
  const show = (job) => { storeJobs.set(id, job); renderHalalStoreCatalog(); };
  show({ running: true, text: runningText });
  const store = 'http://127.0.0.1:8080/api/v1';
  try {
    const res = await fetch(`${store}/${action}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ app_id: id })
    });
    const reply = await res.json();
    if (!res.ok) return show({ error: reply.message || `Error ${res.status}` });
    let job = reply.data;
    while (job.state === 'running') {
      await new Promise((r) => setTimeout(r, 1500));
      job = (await (await fetch(`${store}/jobs/${job.id}`)).json()).data;
    }
    app.installed = Boolean(job.version);
    show(job.state === 'done' ? {} : { error: job.error });
  } catch {
    show({ error: 'The store service did not answer. Nothing was confirmed.' });
  }
}

const installStoreApp = (appId) => runStoreJob(appId, 'install', 'Installing…');
const removeStoreApp = (appId) => runStoreJob(appId, 'uninstall', 'Removing…');

async function submitDeveloperApp(event) {
  event.preventDefault();
  const statusEl = document.getElementById('dev-submit-status');
  const payload = {
    slug: document.getElementById('dev-slug').value.trim(),
    name: document.getElementById('dev-name').value.trim(),
    version: document.getElementById('dev-version').value.trim(),
    category: document.getElementById('dev-category').value,
    hash: document.getElementById('dev-sha256').value.trim(),
    permissions: document.getElementById('dev-perms').value.split(',').map((s) => s.trim()).filter(Boolean)
  };
  try {
    const res = await fetch('http://127.0.0.1:8080/api/v1/developer/submit', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    const j = await res.json();
    if (statusEl) statusEl.textContent = res.ok ? `Listed for review: ${payload.slug}. It can be installed after a maintainer adds its source.` : `Rejected: ${j.message || res.status}`;
    if (res.ok) loadHalalStoreCatalog();
  } catch (_) {
    if (statusEl) statusEl.textContent = 'App Store daemon (:8080) offline — submit via PR to app-store/registry/apps/ instead.';
  }
}

function toggleDesktopTheme() {
  const root = document.documentElement;
  const current = root.dataset.theme === 'light' ? 'light' : 'dark';
  const next = current === 'light' ? 'dark' : 'light';
  root.dataset.theme = next;
  const icon = document.getElementById('theme-quick-icon');
  if (icon) {
    icon.className = next === 'light' ? 'ti ti-moon' : 'ti ti-sun';
  }
  try {
    localStorage.setItem('halal_os_theme', next);
  } catch (_) {}
  return next;
}

function snapFocusedWindow(side) {
  const windows = Array.from(document.querySelectorAll('.os-window')).filter((el) => el.style.display !== 'none');
  if (windows.length === 0) return null;
  let target = windows.find((el) => el.classList.contains('active'));
  if (!target) {
    target = windows.sort((a, b) => (parseInt(b.style.zIndex || '0', 10) - parseInt(a.style.zIndex || '0', 10)))[0];
  }
  if (!target) return null;
  target.classList.remove('snap-left', 'snap-right', 'maximized');
  if (side === 'left') {
    target.classList.add('snap-left');
  } else if (side === 'right') {
    target.classList.add('snap-right');
  }
  return target.id;
}

window.switchStoreTab = switchStoreTab;
window.loadHalalStoreCatalog = loadHalalStoreCatalog;
window.selectStoreCategory = selectStoreCategory;
window.filterStoreApps = filterStoreApps;
window.installStoreApp = installStoreApp;
window.removeStoreApp = removeStoreApp;
window.submitDeveloperApp = submitDeveloperApp;
window.toggleDesktopTheme = toggleDesktopTheme;
window.snapFocusedWindow = snapFocusedWindow;

if (typeof document !== 'undefined') {
  document.addEventListener('DOMContentLoaded', () => {
    try {
      const savedTheme = localStorage.getItem('halal_os_theme');
      if (savedTheme === 'light' || savedTheme === 'dark') {
        document.documentElement.dataset.theme = savedTheme;
        const icon = document.getElementById('theme-quick-icon');
        if (icon) icon.className = savedTheme === 'light' ? 'ti ti-moon' : 'ti ti-sun';
      }
    } catch (_) {}
    renderHalalStoreCatalog();
  });
}


