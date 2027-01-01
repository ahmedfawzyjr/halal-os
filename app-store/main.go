package main

import (
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"time"
)

type AppItem struct {
	ID            string   `json:"id"`
	Slug          string   `json:"slug"`
	Name          string   `json:"name"`
	NameAr        string   `json:"name_ar"`
	Category      string   `json:"category"`
	CategoryAr    string   `json:"category_ar"`
	Version       string   `json:"version"`
	Size          string   `json:"size"`
	Hash          string   `json:"hash"`
	Signature     string   `json:"signature"`
	Developer     string   `json:"developer"`
	License       string   `json:"license"`
	FaithSafety   string   `json:"faith_safety"`
	Description   string   `json:"description"`
	DescriptionAr string   `json:"description_ar"`
	Icon          string   `json:"icon"`
	Permissions   []string `json:"permissions"`
	Installed     bool     `json:"installed"`
	Rating        float64  `json:"rating"`
	Downloads     int      `json:"downloads"` // installs on this machine
	Source        Source   `json:"source"`
	Origin        string   `json:"origin,omitempty"` // repository URL, "submission", or empty for the built-in catalog
}

type InstallRequest struct {
	AppID     string `json:"app_id"`
	PackageID string `json:"package_id"`
	ID        string `json:"id"`
}

type StoreManifest struct {
	Name      string    `json:"name"`
	Version   string    `json:"version"`
	Updated   string    `json:"updated"`
	TotalApps int       `json:"total_apps"`
	PublicKey string    `json:"public_key"`
	Signature string    `json:"signature"`
	Publisher string    `json:"publisher"`
	Telemetry string    `json:"telemetry"`
	Apps      []AppItem `json:"apps"`
}

type Response struct {
	Status  string      `json:"status"`
	Message string      `json:"message"`
	Data    interface{} `json:"data,omitempty"`
}

type PackageParseRequest struct {
	PackageType  string   `json:"package_type"`
	PackageName  string   `json:"package_name"`
	Version      string   `json:"version"`
	SandboxPerms []string `json:"sandbox_permissions"`
	RawManifest  string   `json:"raw_manifest,omitempty"`
}

type PackageParseResponse struct {
	Valid          bool     `json:"valid"`
	PackageType    string   `json:"package_type"`
	PackageName    string   `json:"package_name"`
	Version        string   `json:"version"`
	SandboxProfile string   `json:"sandbox_profile"`
	IsolationScore int      `json:"isolation_score"`
	TelemetryFound bool     `json:"telemetry_found"`
	FaithSafety    string   `json:"faith_safety"`
	Violations     []string `json:"violations"`
}

type RepoSyncRequest struct {
	RepoURL   string `json:"repo_url"`
	PublicKey string `json:"public_key"`
}

func defaultCatalog() []AppItem {
	return []AppItem{
		{
			ID: "1", Slug: "quran-kareem", Name: "Quran Kareem Sovereign Reader", NameAr: "المصحف الشريف والتلاوات",
			Category: "Islamic Suite", CategoryAr: "العلوم الإسلامية", Version: "2.4.0", Size: "48.2 MB",
			Developer: "Halal OS Foundation", License: "GPLv3",
			FaithSafety:   "Verified Halal - Pure Text & Verified Audio Sources",
			Description:   "Complete Uthmani script Quran with offline audio reciters and tafseer.",
			DescriptionAr: "المصحف الشريف بالرسم العثماني برواية حفص مع تفاسير معتمدة بدون إنترنت.",
			Icon:          "ti-book", Permissions: []string{"audio", "local_storage"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "2", Slug: "amina-ai", Name: "Amina AI Assistant", NameAr: "المساعد الذكي أمينة",
			Category: "AI & Productivity", CategoryAr: "الذكاء الاصطناعي", Version: "2.0.0", Size: "1.2 GB",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Zero Cloud Telemetry",
			Description:   "Local sovereign AI engine for prayer tracking, Khushu mode, and offline RAG.",
			DescriptionAr: "محرك الذكاء الاصطناعي المحلي لإدارة الخشوع، استفسارات الفقه وحساب الزكاة.",
			Icon:          "ti-sparkles", Permissions: []string{"microphone", "local_storage"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "3", Slug: "prayer-qibla-suite", Name: "Mawaqeet Prayer & Qibla Suite", NameAr: "مواقيت الصلاة وبوصلة القبلة",
			Category: "Islamic Suite", CategoryAr: "العلوم الإسلامية", Version: "2.1.0", Size: "12.4 MB",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Astronomical Calculations",
			Description:   "Offline prayer calculations across 12 methods and spherical Qibla compass.",
			DescriptionAr: "حساب فلكي دقيق لمواقيت الصلاة وفق 12 معياراً مع بوصلة القبلة.",
			Icon:          "ti-compass", Permissions: []string{"geolocation", "audio", "notifications"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "4", Slug: "zakat-calculator", Name: "Amanah Zakat & Islamic Finance", NameAr: "حاسبة الزكاة والمالية الإسلامية",
			Category: "Finance", CategoryAr: "المالية والاقتصاد", Version: "1.8.0", Size: "8.6 MB",
			Developer: "Amanah Financial Lab", License: "MIT",
			FaithSafety:   "Verified Halal - Strictly Interest-Free",
			Description:   "Shariah-compliant Zakat accounting for gold, silver, savings, and equities.",
			DescriptionAr: "حساب زكاة المال والذهب والفضة وعروض التجارة مع التحقق من النصاب.",
			Icon:          "ti-coins", Permissions: []string{"local_storage"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "5", Slug: "safa-browser", Name: "Safa Clean Browser", NameAr: "متصفح صفا السيادي",
			Category: "Internet & Security", CategoryAr: "الإنترنت والأمان", Version: "3.1.2", Size: "84.0 MB",
			Developer: "Halal Web Project", License: "MPL-2.0",
			FaithSafety:   "Verified Halal - Local Filtering Proxy & DoH",
			Description:   "Faith-safe HTTP filtering proxy and domain shield blocking trackers and haram sites.",
			DescriptionAr: "محرك تصفية ويب محلي يحجب المتتبعات والمحتوى المخالف للقيم الإسلامية.",
			Icon:          "ti-world-shield", Permissions: []string{"network", "filesystem_sandbox"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "6", Slug: "kalam-shell", Name: "Kalam Sovereign Terminal", NameAr: "طرفية كلام الذكية",
			Category: "System Tools", CategoryAr: "أدوات النظام", Version: "2.0.0", Size: "15.1 MB",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Secure Sysadmin Utilities",
			Description:   "Command line interface with package manager (hpm) and security tooling.",
			DescriptionAr: "طرفية أوامر تدعم اللغة العربية وإدارة الحزم وفحص الأمان.",
			Icon:          "ti-terminal-2", Permissions: []string{"filesystem_isolated"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "7", Slug: "hafiz-files", Name: "Hafiz Encrypted File Vault", NameAr: "مدير الملفات والخزينة حفيظ",
			Category: "System Tools", CategoryAr: "أدوات النظام", Version: "2.2.0", Size: "22.5 MB",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Native AES-256-GCM Vault",
			Description:   "Encrypted vault manager with AES-256-GCM, Merkle integrity, and CoW snapshots.",
			DescriptionAr: "مدير خزائن مشفرة بتشفير AES-256-GCM وشجرة Merkle ولقطات استعادة.",
			Icon:          "ti-folder", Permissions: []string{"filesystem"}, Installed: true,
			Source: Source{Type: "builtin"},
		},
		{
			ID: "9", Slug: "libreoffice", Name: "LibreOffice Suite", NameAr: "حزمة ليبر أوفيس المكتبية",
			Category: "Productivity", CategoryAr: "الإنتاجية", Version: "24.8.3", Size: "268.0 MB",
			Developer: "The Document Foundation", License: "MPL-2.0",
			FaithSafety:   "Verified Halal - Offline Open-Source Office",
			Description:   "Full word processor, spreadsheets, and presentations with RTL Arabic support.",
			DescriptionAr: "حزمة مكتبية متكاملة تدعم اللغة العربية واتجاه RTL دون أي تتبع.",
			Icon:          "ti-file-text", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "libreoffice"},
		},
		{
			ID: "10", Slug: "gimp", Name: "GIMP Image Editor", NameAr: "محرر الصور جمب",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "2.10.38", Size: "118.0 MB",
			Developer: "GNU Project", License: "GPLv3",
			FaithSafety:   "Verified Halal - Local Graphics Suite",
			Description:   "Professional open-source raster image editing and retouching studio.",
			DescriptionAr: "استوديو تصميم وتعديل صور احترافي مفتوح المصدر بالكامل.",
			Icon:          "ti-photo-edit", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "gimp"},
		},
		{
			ID: "11", Slug: "inkscape", Name: "Inkscape Vector Studio", NameAr: "إنكسكيب للرسوم المتجهة",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "1.4.0", Size: "94.5 MB",
			Developer: "Inkscape Project", License: "GPLv3",
			FaithSafety:   "Verified Halal - Offline SVG & Calligraphy",
			Description:   "Vector graphics editor ideal for Islamic geometric art and typography.",
			DescriptionAr: "محرر رسومات متجهة مثالي للزخارف الهندسية الإسلامية والخط العربي.",
			Icon:          "ti-vector-bezier", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "inkscape"},
		},
		{
			ID: "12", Slug: "kdenlive", Name: "Kdenlive Video Editor", NameAr: "مونتاج الفيديو كيدينلايف",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "24.08.2", Size: "182.0 MB",
			Developer: "KDE Community", License: "GPLv3",
			FaithSafety:   "Verified Halal - Offline Non-Linear Editor",
			Description:   "Multi-track open-source video editor for educational and dawah media.",
			DescriptionAr: "برنامج مونتاج فيديو متعدد المسارات لإنتاج المحتوى التعليمي والدعوي.",
			Icon:          "ti-movie", Permissions: []string{"filesystem", "audio"}, Installed: false,
			Source: Source{Type: "apt", Package: "kdenlive"},
		},
		{
			ID: "13", Slug: "obs-studio", Name: "OBS Studio", NameAr: "أو بي إس للبث والتسجيل",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "30.2.3", Size: "140.0 MB",
			Developer: "OBS Project", License: "GPLv2+",
			FaithSafety:   "Verified Halal - Local Recording & Streaming",
			Description:   "Open-source screen recording and live lecture streaming studio.",
			DescriptionAr: "أداة تسجيل الشاشة وبث الدروس والمحاضرات بجودة عالية.",
			Icon:          "ti-video", Permissions: []string{"camera", "microphone", "network"}, Installed: false,
			Source: Source{Type: "apt", Package: "obs-studio"},
		},
		{
			ID: "14", Slug: "vlc-media", Name: "VLC Media Player", NameAr: "مشغل الوسائط VLC",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "3.0.21", Size: "44.0 MB",
			Developer: "VideoLAN", License: "GPLv2+",
			FaithSafety:   "Verified Halal - Zero Ads & Zero Telemetry",
			Description:   "Universal offline audio and video player with subtitle support.",
			DescriptionAr: "مشغل صوت وفيديو شامل بدون إعلانات أو تتبع مع دعم الترجمة العربية.",
			Icon:          "ti-player-play", Permissions: []string{"filesystem", "audio"}, Installed: false,
			Source: Source{Type: "apt", Package: "vlc"},
		},
		{
			ID: "15", Slug: "thunderbird", Name: "Mozilla Thunderbird", NameAr: "البريد الإلكتروني ثندربيرد",
			Category: "Communication", CategoryAr: "التواصل", Version: "128.4.0", Size: "112.0 MB",
			Developer: "MZLA / Mozilla", License: "MPL-2.0",
			FaithSafety:   "Verified Halal - OpenPGP Encrypted Email",
			Description:   "Privacy-focused email, calendar, and contacts client with native OpenPGP.",
			DescriptionAr: "عميل بريد وتقويم يدعم التشفير التام OpenPGP ويحمي الخصوصية.",
			Icon:          "ti-mail", Permissions: []string{"network", "local_storage"}, Installed: false,
			Source: Source{Type: "apt", Package: "thunderbird"},
		},
		{
			ID: "16", Slug: "keepassxc", Name: "KeePassXC Password Vault", NameAr: "خزينة كلمات السر KeePassXC",
			Category: "Privacy & Security", CategoryAr: "الخصوصية والأمان", Version: "2.7.9", Size: "26.4 MB",
			Developer: "KeePassXC Team", License: "GPLv3",
			FaithSafety:   "Verified Halal - Offline Argon2id/AES-256 Vault",
			Description:   "Cross-platform offline password manager with hardware key and TOTP support.",
			DescriptionAr: "مدير كلمات سر مشفر أوفلاين بالكامل مع دعم مفاتيح FIDO2 وTOTP.",
			Icon:          "ti-key", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "keepassxc"},
		},
		{
			ID: "17", Slug: "nextcloud-desktop", Name: "Nextcloud Desktop Sync", NameAr: "عميل المزامنة Nextcloud",
			Category: "Productivity", CategoryAr: "الإنتاجية", Version: "3.14.2", Size: "62.0 MB",
			Developer: "Nextcloud GmbH", License: "GPLv2+",
			FaithSafety:   "Verified Halal - Self-Hosted Sovereign Cloud",
			Description:   "Self-hosted file sync client with end-to-end encryption support.",
			DescriptionAr: "مزامنة ملفات ذاتية الاستضافة بديل سيادي لخدمات السحابة المغلقة.",
			Icon:          "ti-cloud-lock", Permissions: []string{"network", "filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "nextcloud-desktop"},
		},
		{
			ID: "18", Slug: "signal-desktop", Name: "Signal Private Messenger", NameAr: "تطبيق المراسلة المشفر Signal",
			Category: "Communication", CategoryAr: "التواصل", Version: "7.32.0", Size: "136.0 MB",
			Developer: "Signal Foundation", License: "AGPLv3",
			FaithSafety:   "Verified Halal - E2E Encrypted Messaging",
			Description:   "Zero-metadata end-to-end encrypted messaging and voice/video calling.",
			DescriptionAr: "مراسلة ومكالمات مشفرة من الطرف للطرف دون جمع بيانات وصفية.",
			Icon:          "ti-message-lock", Permissions: []string{"network", "microphone", "camera"}, Installed: false,
			Source: Source{Type: "flatpak", Package: "org.signal.Signal"},
		},
		{
			ID: "19", Slug: "element-matrix", Name: "Element (Matrix Client)", NameAr: "إليمنت — شبكة Matrix الحرة",
			Category: "Communication", CategoryAr: "التواصل", Version: "1.11.84", Size: "110.0 MB",
			Developer: "Element / Matrix", License: "Apache-2.0",
			FaithSafety:   "Verified Halal - Federated & Self-Hostable",
			Description:   "Decentralized Matrix chat client ideal for mosque and family communities.",
			DescriptionAr: "عميل محادثات لا مركزي مثالي لمجتمعات المساجد والمدارس والعائلات.",
			Icon:          "ti-users-group", Permissions: []string{"network", "microphone"}, Installed: false,
			Source: Source{Type: "flatpak", Package: "im.riot.Riot"},
		},
		{
			ID: "20", Slug: "vscodium", Name: "VSCodium Code Editor", NameAr: "محرر الأكواد VSCodium",
			Category: "Development", CategoryAr: "التطوير والبرمجة", Version: "1.95.2", Size: "128.0 MB",
			Developer: "VSCodium Community", License: "MIT",
			FaithSafety:   "Verified Halal - Telemetry-Free IDE",
			Description:   "Community-driven binary build of VS Code with all telemetry stripped out.",
			DescriptionAr: "نسخة مفتوحة وخالية تماماً من التتبع من محرر الأكواد للمطورين.",
			Icon:          "ti-code", Permissions: []string{"filesystem", "network"}, Installed: false,
			Source: Source{Type: "flatpak", Package: "com.vscodium.codium"},
		},
		{
			ID: "21", Slug: "blender", Name: "Blender 3D Suite", NameAr: "بلندر للتصميم ثلاثي الأبعاد",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "4.2.3", Size: "312.0 MB",
			Developer: "Blender Foundation", License: "GPLv3",
			FaithSafety:   "Verified Halal - Offline 3D Creation",
			Description:   "Open-source 3D modeling, architectural visualization, and animation suite.",
			DescriptionAr: "منصة تصميم ثلاثي الأبعاد ومعماري وتحريك مفتوحة المصدر بالكامل.",
			Icon:          "ti-cube", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "blender"},
		},
		{
			ID: "22", Slug: "audacity", Name: "Audacity Audio Studio", NameAr: "أوداسيتي لتحرير الصوت",
			Category: "Media & Design", CategoryAr: "الوسائط والتصميم", Version: "3.7.0", Size: "38.5 MB",
			Developer: "Audacity Team", License: "GPLv3",
			FaithSafety:   "Verified Halal - Offline Recitation & Podcast Editor",
			Description:   "Multi-track audio recorder and editor for Quran recitations and lectures.",
			DescriptionAr: "مسجل ومحرر صوتيات متعدد المسارات للتلاوات والبودكاست الهادف.",
			Icon:          "ti-wave-sine", Permissions: []string{"microphone", "audio", "filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "audacity"},
		},
		{
			ID: "23", Slug: "anki-srs", Name: "Anki Spaced Repetition", NameAr: "آنكي لحفظ القرآن والعلوم",
			Category: "Education", CategoryAr: "التعليم", Version: "24.06.3", Size: "76.0 MB",
			Developer: "Anki Project", License: "AGPLv3",
			FaithSafety:   "Verified Halal - Offline Memorization Tool",
			Description:   "Flashcard memorization engine ideal for Quran Hifz, Arabic vocab, and study.",
			DescriptionAr: "تطبيق تكرار متباعد مثالي لحفظ القرآن ومفردات العربية والمواد الدراسية.",
			Icon:          "ti-cards", Permissions: []string{"local_storage", "audio"}, Installed: false,
			Source: Source{Type: "flatpak", Package: "net.ankiweb.Anki"},
		},
		{
			ID: "24", Slug: "calibre-ebook", Name: "Calibre E-Book Library", NameAr: "مكتبة كاليبر للكتب الرقمية",
			Category: "Education", CategoryAr: "التعليم", Version: "7.21.0", Size: "124.0 MB",
			Developer: "Kovid Goyal", License: "GPLv3",
			FaithSafety:   "Verified Halal - Sovereign Offline Library",
			Description:   "Manage, convert, and read Islamic and scientific PDF/EPUB libraries offline.",
			DescriptionAr: "إدارة وقراءة وتحويل الكتب الإسلامية والعلمية (PDF/EPUB) بدون إنترنت.",
			Icon:          "ti-books", Permissions: []string{"filesystem"}, Installed: false,
			Source: Source{Type: "apt", Package: "calibre"},
		},
	}
}

type AppReview struct {
	Author    string `json:"author"`
	Rating    int    `json:"rating"`
	Comment   string `json:"comment"`
	CreatedAt string `json:"created_at"`
}

type FamilyPolicy struct {
	Enabled           bool     `json:"enabled"`
	BlockedCategories []string `json:"blocked_categories"`
	BlockedSlugs      []string `json:"blocked_slugs"`
}

// StoreServer encapsulates isolated state and Ed25519 signing keys.
type StoreServer struct {
	mu           sync.RWMutex
	dataDir      string
	pubKey       ed25519.PublicKey
	privKey      ed25519.PrivateKey
	catalog      []AppItem
	reviews      map[string][]AppReview
	familyPolicy FamilyPolicy
	installer    Installer
	installLock  sync.Mutex
	jobs         []*Job
	jobSeq       int
}

func NewStoreServer(dataDir string) (*StoreServer, error) {
	if dataDir == "" {
		dataDir = filepath.Join(".", "data")
	}
	pub, priv, err := loadOrCreateEd25519Key(dataDir)
	if err != nil {
		return nil, fmt.Errorf("init ed25519 root key: %w", err)
	}
	s := &StoreServer{
		dataDir: dataDir,
		pubKey:  pub,
		privKey: priv,
		catalog: defaultCatalog(),
		reviews: make(map[string][]AppReview),

		installer: systemInstaller{},
	}
	s.loadCatalogState()
	for i := range s.catalog {
		if app := &s.catalog[i]; app.Source.check() == nil {
			app.Installed = s.installer.Version(app.Source) != ""
		}
		if s.catalog[i].Signature == "" {
			s.catalog[i].Signature = signApp(s.privKey, s.catalog[i])
		}
	}
	return s, nil
}

func (s *StoreServer) catalogPath() string {
	return filepath.Join(s.dataDir, "store_catalog.json")
}

func (s *StoreServer) loadCatalogState() {
	raw, err := os.ReadFile(s.catalogPath())
	if err != nil {
		return
	}
	var loaded []AppItem
	if err := json.Unmarshal(raw, &loaded); err != nil {
		return
	}
	known := make(map[string]int, len(s.catalog))
	for i, app := range s.catalog {
		known[app.Slug] = i
	}
	for _, app := range loaded {
		if i, ok := known[app.Slug]; ok {
			// The compiled catalog wins; only local state is kept
			s.catalog[i].Downloads, s.catalog[i].Rating = app.Downloads, app.Rating
		} else if app.Origin != "" {
			s.catalog = append(s.catalog, app)
		}
	}
}

func (s *StoreServer) saveCatalogStateLocked() error {
	data, err := json.MarshalIndent(s.catalog, "", "  ")
	if err != nil {
		return err
	}
	tmp := s.catalogPath() + ".tmp"
	if err := os.WriteFile(tmp, data, 0644); err != nil {
		return err
	}
	return os.Rename(tmp, s.catalogPath())
}

func (s *StoreServer) nextIDLocked() string {
	max := 0
	for _, app := range s.catalog {
		if n, err := strconv.Atoi(app.ID); err == nil && n > max {
			max = n
		}
	}
	return strconv.Itoa(max + 1)
}

// verifyAppSignature checks the entry against this store's key, and that files
// from outside apt and flatpak carry a SHA-256.
func (s *StoreServer) verifyAppSignature(app AppItem) bool {
	if (app.Hash != "" || app.Source.Type == "") && !isValidSHA256Hex(app.Hash) || app.FaithSafety == "" {
		return false
	}
	return verifyEd25519Hex(s.pubKey, canonicalAppBytes(app), app.Signature) == nil
}

func setCORS(w http.ResponseWriter) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
	w.Header().Set("Access-Control-Allow-Headers", "Content-Type, Authorization")
	w.Header().Set("X-Halal-Store", "Halal-OS-AppStore-v2.0")
}

func (s *StoreServer) healthHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	s.mu.RLock()
	count := len(s.catalog)
	s.mu.RUnlock()
	_ = json.NewEncoder(w).Encode(map[string]interface{}{
		"status":      "healthy",
		"service":     "Halal OS App Store Daemon",
		"version":     "2.0.0",
		"catalog_len": count,
		"security":    "Ed25519 + SHA-256 Verified Registry",
		"public_key":  hex.EncodeToString(s.pubKey),
		"timestamp":   time.Now().UTC().Format(time.RFC3339),
	})
}

func (s *StoreServer) filterCatalog(category, query string) []AppItem {
	s.mu.RLock()
	defer s.mu.RUnlock()
	catLow := strings.ToLower(strings.TrimSpace(category))
	qLow := strings.ToLower(strings.TrimSpace(query))
	out := make([]AppItem, 0, len(s.catalog))
	for _, app := range s.catalog {
		if catLow != "" && catLow != "all" {
			if !strings.EqualFold(app.Category, category) && !strings.EqualFold(app.CategoryAr, category) {
				continue
			}
		}
		if qLow != "" {
			hay := strings.ToLower(app.Name + " " + app.NameAr + " " + app.Slug + " " + app.Description + " " + app.Category)
			if !strings.Contains(hay, qLow) {
				continue
			}
		}
		out = append(out, app)
	}
	return out
}

func (s *StoreServer) catalogHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	items := s.filterCatalog(r.URL.Query().Get("category"), r.URL.Query().Get("q"))
	_ = json.NewEncoder(w).Encode(items)
}

func (s *StoreServer) searchHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	q := r.URL.Query().Get("q")
	items := s.filterCatalog(r.URL.Query().Get("category"), q)
	_ = json.NewEncoder(w).Encode(Response{
		Status:  "Success",
		Message: fmt.Sprintf("Found %d application(s)", len(items)),
		Data:    items,
	})
}

func (s *StoreServer) categoriesHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	categories := []map[string]string{
		{"id": "all", "name": "All Applications", "name_ar": "جميع التطبيقات", "icon": "ti-apps"},
		{"id": "islamic", "name": "Islamic Suite", "name_ar": "العلوم الإسلامية", "icon": "ti-moon-stars"},
		{"id": "ai", "name": "AI & Productivity", "name_ar": "الذكاء الاصطناعي", "icon": "ti-sparkles"},
		{"id": "system", "name": "System Tools", "name_ar": "أدوات النظام", "icon": "ti-terminal-2"},
		{"id": "security", "name": "Internet & Security", "name_ar": "الإنترنت والأمان", "icon": "ti-shield-lock"},
		{"id": "finance", "name": "Finance", "name_ar": "المالية والاقتصاد", "icon": "ti-coins"},
	}
	_ = json.NewEncoder(w).Encode(categories)
}

func (s *StoreServer) appDetailHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	parts := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	if len(parts) < 4 {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Invalid app id"})
		return
	}
	appID := parts[3]
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, app := range s.catalog {
		if app.ID == appID || app.Slug == appID {
			_ = json.NewEncoder(w).Encode(app)
			return
		}
	}
	w.WriteHeader(http.StatusNotFound)
	_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Application not found"})
}

func (s *StoreServer) installHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	if r.Method != http.MethodPost {
		w.WriteHeader(http.StatusMethodNotAllowed)
		return
	}
	var req InstallRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Invalid JSON body"})
		return
	}
	targetID := req.AppID
	if targetID == "" {
		targetID = req.PackageID
	}
	if targetID == "" {
		targetID = req.ID
	}
	if targetID == "" {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Missing app_id"})
		return
	}

	s.mu.Lock()
	defer s.mu.Unlock()
	for _, app := range s.catalog {
		if app.ID == targetID || app.Slug == targetID {
			if s.familyPolicy.Enabled {
				for _, bs := range s.familyPolicy.BlockedSlugs {
					if strings.EqualFold(bs, app.Slug) {
						w.WriteHeader(http.StatusForbidden)
						_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Blocked by family safety policy"})
						return
					}
				}
				for _, bc := range s.familyPolicy.BlockedCategories {
					if strings.EqualFold(bc, app.Category) {
						w.WriteHeader(http.StatusForbidden)
						_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Category blocked by family safety policy"})
						return
					}
				}
			}
			if !s.verifyAppSignature(app) {
				w.WriteHeader(http.StatusUnprocessableEntity)
				_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Catalog signature verification failed"})
				return
			}
			s.startPackageAction(w, "install", app)
			return
		}
	}
	w.WriteHeader(http.StatusNotFound)
	_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "App ID not found"})
}

func (s *StoreServer) uninstallHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	if r.Method != http.MethodPost {
		w.WriteHeader(http.StatusMethodNotAllowed)
		return
	}
	var req InstallRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Invalid JSON body"})
		return
	}
	targetID := req.AppID
	if targetID == "" {
		targetID = req.PackageID
	}
	if targetID == "" {
		targetID = req.ID
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, app := range s.catalog {
		if app.ID == targetID || app.Slug == targetID {
			s.startPackageAction(w, "remove", app)
			return
		}
	}
	w.WriteHeader(http.StatusNotFound)
	_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "App ID not found"})
}

func (s *StoreServer) manifestHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	s.mu.RLock()
	apps := make([]AppItem, len(s.catalog))
	copy(apps, s.catalog)
	s.mu.RUnlock()

	appsJSON, _ := json.Marshal(apps)
	sigHex := hex.EncodeToString(ed25519.Sign(s.privKey, appsJSON))

	manifest := StoreManifest{
		Name:      "Halal OS Sovereign App Catalog",
		Version:   "2.4.0",
		Updated:   time.Now().UTC().Format(time.RFC3339),
		TotalApps: len(apps),
		PublicKey: hex.EncodeToString(s.pubKey),
		Signature: sigHex,
		Publisher: "Halal OS Sovereign Foundation",
		Telemetry: "Zero - 100% Offline Air-Gapped Capable",
		Apps:      apps,
	}
	_ = json.NewEncoder(w).Encode(Response{
		Status:  "Success",
		Message: "Ed25519-signed App Catalog Manifest generated",
		Data:    manifest,
	})
}

func (s *StoreServer) packageParseHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodOptions {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	if r.Method != http.MethodPost {
		w.WriteHeader(http.StatusMethodNotAllowed)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Method not allowed"})
		return
	}
	var req PackageParseRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Invalid manifest payload: " + err.Error()})
		return
	}
	if req.PackageName == "" {
		req.PackageName = "org.halalos.generic_app"
	}
	if req.PackageType == "" {
		req.PackageType = "flatpak"
	}

	// Also parse raw Flatpak key=value lines if provided
	perms := append([]string(nil), req.SandboxPerms...)
	if req.RawManifest != "" {
		for _, line := range strings.Split(req.RawManifest, "\n") {
			trimmed := strings.TrimSpace(line)
			if strings.HasPrefix(trimmed, "--") || strings.Contains(trimmed, "filesystem=") {
				perms = append(perms, trimmed)
			}
		}
	}

	violations := make([]string, 0)
	telemetryFound := false
	for _, perm := range perms {
		pLower := strings.ToLower(perm)
		if strings.Contains(pLower, "telemetry") || strings.Contains(pLower, "analytics") || strings.Contains(pLower, "metrics.cloud") {
			telemetryFound = true
			violations = append(violations, fmt.Sprintf("Forbidden telemetry permission: %s", perm))
		}
		if strings.Contains(pLower, "filesystem=host") || strings.Contains(pLower, "root") {
			violations = append(violations, fmt.Sprintf("Insecure unsandboxed filesystem permission: %s", perm))
		}
	}

	score := 95 - len(violations)*30
	if score < 0 {
		score = 0
	}
	respData := PackageParseResponse{
		Valid:          len(violations) == 0,
		PackageType:    req.PackageType,
		PackageName:    req.PackageName,
		Version:        req.Version,
		SandboxProfile: "Bubblewrap Sovereign Sandbox Profile",
		IsolationScore: score,
		TelemetryFound: telemetryFound,
		FaithSafety:    "Passed Static Manifest Check",
		Violations:     violations,
	}
	status := "Success"
	msg := fmt.Sprintf("Package manifest '%s' passed sandbox checks", req.PackageName)
	if len(violations) > 0 {
		status = "Warning"
		msg = fmt.Sprintf("Package manifest '%s' has %d sandbox violation(s)", req.PackageName, len(violations))
	}
	_ = json.NewEncoder(w).Encode(Response{Status: status, Message: msg, Data: respData})
}

func (s *StoreServer) developerSubmitHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method != http.MethodPost {
		w.WriteHeader(http.StatusMethodNotAllowed)
		return
	}
	var app AppItem
	if err := json.NewDecoder(r.Body).Decode(&app); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Invalid JSON"})
		return
	}
	if !slugRE.MatchString(app.Slug) || app.Name == "" || app.Version == "" || !isValidSHA256Hex(app.Hash) {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "slug, name, version, and 64-hex SHA-256 hash required"})
		return
	}
	for _, perm := range app.Permissions {
		pl := strings.ToLower(perm)
		if strings.Contains(pl, "telemetry") || strings.Contains(pl, "analytics") {
			w.WriteHeader(http.StatusUnprocessableEntity)
			_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Telemetry permissions are prohibited in Halal Store"})
			return
		}
	}
	if app.FaithSafety == "" {
		app.FaithSafety = "Pending Community Review - Static Check Passed"
	}
	s.mu.Lock()
	for _, known := range s.catalog {
		if known.Slug == app.Slug {
			s.mu.Unlock()
			w.WriteHeader(http.StatusConflict)
			_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "slug is already taken"})
			return
		}
	}
	app.ID = s.nextIDLocked()
	app.Origin, app.Source, app.Installed, app.Downloads, app.Rating = "submission", Source{}, false, 0, 0
	app.Signature = signApp(s.privKey, app)
	s.catalog = append(s.catalog, app)
	_ = s.saveCatalogStateLocked()
	s.mu.Unlock()
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "App listed for review; it cannot be installed before a maintainer adds its source", Data: app})
}

func (s *StoreServer) appReviewsHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	parts := strings.Split(strings.Trim(r.URL.Path, "/"), "/")
	if len(parts) < 5 {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	appID := parts[3]
	if r.Method == http.MethodPost {
		var rev AppReview
		if err := json.NewDecoder(r.Body).Decode(&rev); err != nil || rev.Rating < 1 || rev.Rating > 5 {
			w.WriteHeader(http.StatusBadRequest)
			_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Rating must be 1..5"})
			return
		}
		if rev.Author == "" {
			rev.Author = "anonymous"
		}
		rev.CreatedAt = time.Now().UTC().Format(time.RFC3339)
		s.mu.Lock()
		s.reviews[appID] = append(s.reviews[appID], rev)
		var sum int
		for _, rv := range s.reviews[appID] {
			sum += rv.Rating
		}
		avg := float64(sum) / float64(len(s.reviews[appID]))
		for i := range s.catalog {
			if s.catalog[i].ID == appID || s.catalog[i].Slug == appID {
				s.catalog[i].Rating = avg
			}
		}
		s.mu.Unlock()
		w.WriteHeader(http.StatusCreated)
		_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "Review saved", Data: map[string]interface{}{"review": rev, "average_rating": avg}})
		return
	}
	s.mu.RLock()
	list := s.reviews[appID]
	if list == nil {
		list = []AppReview{}
	}
	s.mu.RUnlock()
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: fmt.Sprintf("%d review(s)", len(list)), Data: list})
}

func (s *StoreServer) updatesCheckHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	var req struct {
		Installed map[string]string `json:"installed"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		return
	}
	s.mu.RLock()
	updates := make([]map[string]string, 0)
	for _, app := range s.catalog {
		if cur, ok := req.Installed[app.Slug]; ok && cur != app.Version {
			updates = append(updates, map[string]string{"slug": app.Slug, "current": cur, "available": app.Version})
		}
	}
	s.mu.RUnlock()
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: fmt.Sprintf("%d update(s) available", len(updates)), Data: updates})
}

func (s *StoreServer) familyPolicyHandler(w http.ResponseWriter, r *http.Request) {
	setCORS(w)
	if r.Method == http.MethodPost {
		var p FamilyPolicy
		if err := json.NewDecoder(r.Body).Decode(&p); err != nil {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		s.mu.Lock()
		s.familyPolicy = p
		s.mu.Unlock()
		_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "Family policy updated", Data: p})
		return
	}
	s.mu.RLock()
	p := s.familyPolicy
	s.mu.RUnlock()
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "Current family policy", Data: p})
}

func (s *StoreServer) metricsHandler(w http.ResponseWriter, r *http.Request) {
	s.mu.RLock()
	total, installed := len(s.catalog), 0
	for _, a := range s.catalog {
		if a.Installed {
			installed++
		}
	}
	s.mu.RUnlock()
	w.Header().Set("Content-Type", "text/plain; version=0.0.4")
	fmt.Fprintf(w, "# HELP halal_store_apps_total Catalog apps\n# TYPE halal_store_apps_total gauge\nhalal_store_apps_total %d\n", total)
	fmt.Fprintf(w, "# HELP halal_store_apps_installed Installed apps\n# TYPE halal_store_apps_installed gauge\nhalal_store_apps_installed %d\n", installed)
}

func (s *StoreServer) appDetailOrReviewsHandler(w http.ResponseWriter, r *http.Request) {
	if strings.HasSuffix(r.URL.Path, "/reviews") {
		s.appReviewsHandler(w, r)
		return
	}
	s.appDetailHandler(w, r)
}

func (s *StoreServer) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/health", s.healthHandler)
	mux.HandleFunc("/metrics", s.metricsHandler)
	mux.HandleFunc("/api/health", s.healthHandler)
	mux.HandleFunc("/api/catalog", s.catalogHandler)
	mux.HandleFunc("/api/v1/catalog", s.catalogHandler)
	mux.HandleFunc("/api/v1/search", s.searchHandler)
	mux.HandleFunc("/api/v1/categories", s.categoriesHandler)
	mux.HandleFunc("/api/v1/apps/manifest", s.manifestHandler)
	mux.HandleFunc("/api/v1/apps/", s.appDetailOrReviewsHandler)
	mux.HandleFunc("/api/v1/install", s.installHandler)
	mux.HandleFunc("/api/v1/uninstall", s.uninstallHandler)
	mux.HandleFunc("/api/v1/jobs/", s.jobsHandler)
	mux.HandleFunc("/api/v1/packages/parse", s.packageParseHandler)
	mux.HandleFunc("/api/v1/repos/sync", s.repoSyncHandler)
	mux.HandleFunc("/api/v1/developer/submit", s.developerSubmitHandler)
	mux.HandleFunc("/api/v1/updates/check", s.updatesCheckHandler)
	mux.HandleFunc("/api/v1/family/policy", s.familyPolicyHandler)
	return guardOrigin(mux)
}

func main() {
	portFlag := flag.Int("port", 8080, "Port to run the Halal OS App Store server on")
	dataDirFlag := flag.String("data-dir", os.Getenv("HALAL_STORE_DATA_DIR"), "Persistent state & Ed25519 key directory")
	action := flag.String("package-action", "", "install or remove the app given by -slug as root, then exit")
	slug := flag.String("slug", "", "catalog app for -package-action")
	flag.Parse()
	if *action != "" {
		if err := runPackageAction(*action, *slug); err != nil {
			log.Fatal(err)
		}
		return
	}

	srv, err := NewStoreServer(*dataDirFlag)
	if err != nil {
		log.Fatalf("Failed to initialize App Store server: %v", err)
	}
	addr := listenAddr(strconv.Itoa(*portFlag))
	fmt.Println("------------------------------------------------------------")
	fmt.Printf("☪ Halal OS Store Server v2.0 running on http://%s\n", addr)
	fmt.Println("🔒 Ed25519 Root Signing & SHA-256 Registry Verification: ACTIVE")
	fmt.Println("------------------------------------------------------------")
	log.Fatal(http.ListenAndServe(addr, srv.Handler()))
}
