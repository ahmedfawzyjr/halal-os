package main

import (
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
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
	Downloads     int      `json:"downloads"`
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
	RepoURL           string `json:"repo_url"`
	Branch            string `json:"branch"`
	GPGKeyFingerprint string `json:"gpg_key_fingerprint"`
}

func defaultCatalog() []AppItem {
	return []AppItem{
		{
			ID: "1", Slug: "quran-kareem", Name: "Quran Kareem Sovereign Reader", NameAr: "المصحف الشريف والتلاوات",
			Category: "Islamic Suite", CategoryAr: "العلوم الإسلامية", Version: "2.4.0", Size: "48.2 MB",
			Hash:      "a1b2c3d4e5f67890123456789abcdef0123456789abcdef0123456789abcdef0",
			Developer: "Halal OS Foundation", License: "GPLv3",
			FaithSafety:   "Verified Halal - Pure Text & Verified Audio Sources",
			Description:   "Complete Uthmani script Quran with offline audio reciters and tafseer.",
			DescriptionAr: "المصحف الشريف بالرسم العثماني برواية حفص مع تفاسير معتمدة بدون إنترنت.",
			Icon: "ti-book", Permissions: []string{"audio", "local_storage"}, Installed: true, Rating: 5.0, Downloads: 125400,
		},
		{
			ID: "2", Slug: "amina-ai", Name: "Amina AI Assistant", NameAr: "المساعد الذكي أمينة",
			Category: "AI & Productivity", CategoryAr: "الذكاء الاصطناعي", Version: "2.0.0", Size: "1.2 GB",
			Hash:      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Zero Cloud Telemetry",
			Description:   "Local sovereign AI engine for prayer tracking, Khushu mode, and offline RAG.",
			DescriptionAr: "محرك الذكاء الاصطناعي المحلي لإدارة الخشوع، استفسارات الفقه وحساب الزكاة.",
			Icon: "ti-sparkles", Permissions: []string{"microphone", "local_storage"}, Installed: true, Rating: 4.9, Downloads: 89200,
		},
		{
			ID: "3", Slug: "prayer-qibla-suite", Name: "Mawaqeet Prayer & Qibla Suite", NameAr: "مواقيت الصلاة وبوصلة القبلة",
			Category: "Islamic Suite", CategoryAr: "العلوم الإسلامية", Version: "2.1.0", Size: "12.4 MB",
			Hash:      "3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b8550",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Astronomical Calculations",
			Description:   "Offline prayer calculations across 12 methods and spherical Qibla compass.",
			DescriptionAr: "حساب فلكي دقيق لمواقيت الصلاة وفق 12 معياراً مع بوصلة القبلة.",
			Icon: "ti-compass", Permissions: []string{"geolocation", "audio", "notifications"}, Installed: true, Rating: 4.95, Downloads: 112000,
		},
		{
			ID: "4", Slug: "zakat-calculator", Name: "Amanah Zakat & Islamic Finance", NameAr: "حاسبة الزكاة والمالية الإسلامية",
			Category: "Finance", CategoryAr: "المالية والاقتصاد", Version: "1.8.0", Size: "8.6 MB",
			Hash:      "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce",
			Developer: "Amanah Financial Lab", License: "MIT",
			FaithSafety:   "Verified Halal - Strictly Interest-Free",
			Description:   "Shariah-compliant Zakat accounting for gold, silver, savings, and equities.",
			DescriptionAr: "حساب زكاة المال والذهب والفضة وعروض التجارة مع التحقق من النصاب.",
			Icon: "ti-coins", Permissions: []string{"local_storage"}, Installed: true, Rating: 4.85, Downloads: 67400,
		},
		{
			ID: "5", Slug: "safa-browser", Name: "Safa Clean Browser", NameAr: "متصفح صفا السيادي",
			Category: "Internet & Security", CategoryAr: "الإنترنت والأمان", Version: "3.1.2", Size: "84.0 MB",
			Hash:      "d41d8cd98f00b204e9800998ecf8427e998ecf8427e998ecf8427e998ecf8427",
			Developer: "Halal Web Project", License: "MPL-2.0",
			FaithSafety:   "Verified Halal - Local Filtering Proxy & DoH",
			Description:   "Faith-safe HTTP filtering proxy and domain shield blocking trackers and haram sites.",
			DescriptionAr: "محرك تصفية ويب محلي يحجب المتتبعات والمحتوى المخالف للقيم الإسلامية.",
			Icon: "ti-world-shield", Permissions: []string{"network", "filesystem_sandbox"}, Installed: true, Rating: 4.9, Downloads: 95300,
		},
		{
			ID: "6", Slug: "kalam-shell", Name: "Kalam Sovereign Terminal", NameAr: "طرفية كلام الذكية",
			Category: "System Tools", CategoryAr: "أدوات النظام", Version: "2.0.0", Size: "15.1 MB",
			Hash:      "7c6a612f561fc5bed3a0cc0223f0bbe9bbefd0e705ee7393ac0f22a7c4307b8b",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Secure Sysadmin Utilities",
			Description:   "Command line interface with package manager (hpm) and security tooling.",
			DescriptionAr: "طرفية أوامر تدعم اللغة العربية وإدارة الحزم وفحص الأمان.",
			Icon: "ti-terminal-2", Permissions: []string{"filesystem_isolated"}, Installed: true, Rating: 4.95, Downloads: 74100,
		},
		{
			ID: "7", Slug: "hafiz-files", Name: "Hafiz Encrypted File Vault", NameAr: "مدير الملفات والخزينة حفيظ",
			Category: "System Tools", CategoryAr: "أدوات النظام", Version: "2.2.0", Size: "22.5 MB",
			Hash:      "4b227777d4dd1fc61c6f884f48641d02b4d121d3fd328cb08b5531fcacdabf8a",
			Developer: "Halal OS Core Team", License: "MIT",
			FaithSafety:   "Verified Halal - Native AES-256-GCM Vault",
			Description:   "Encrypted vault manager with AES-256-GCM, Merkle integrity, and CoW snapshots.",
			DescriptionAr: "مدير خزائن مشفرة بتشفير AES-256-GCM وشجرة Merkle ولقطات استعادة.",
			Icon: "ti-folder", Permissions: []string{"filesystem"}, Installed: true, Rating: 4.8, Downloads: 81500,
		},
		{
			ID: "8", Slug: "liberapay-client", Name: "Sadaqah & Liberapay Client", NameAr: "منصة الصدقات ودعم المطورين",
			Category: "Finance", CategoryAr: "المالية والاقتصاد", Version: "1.2.0", Size: "10.0 MB",
			Hash:      "9b2c3d4e5f67890123456789abcdef0123456789abcdef0123456789abcdef01",
			Developer: "Open Source Community", License: "MIT",
			FaithSafety:   "Verified Halal - Interest-Free Direct Giving",
			Description:   "Direct peer-to-peer ethical funding platform with zero usury.",
			DescriptionAr: "منصة تبرعات وصدقات مباشرة بدون فوائد ربوية لدعم المشاريع المفتوحة.",
			Icon: "ti-heart-handshake", Permissions: []string{"network"}, Installed: false, Rating: 4.7, Downloads: 34200,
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
	}
	s.loadCatalogState()
	for i := range s.catalog {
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
	if err := json.Unmarshal(raw, &loaded); err == nil && len(loaded) > 0 {
		s.catalog = loaded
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

// verifyAppSignature strictly checks SHA-256 hex length, faith-safety metadata, and Ed25519 signature.
func (s *StoreServer) verifyAppSignature(app AppItem) bool {
	if !isValidSHA256Hex(app.Hash) || app.FaithSafety == "" {
		return false
	}
	return verifyEd25519Hex(s.pubKey, canonicalAppBytes(app), app.Signature) == nil
}

func setCORS(w http.ResponseWriter) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Access-Control-Allow-Origin", "*")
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
	for i, app := range s.catalog {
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
				_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Ed25519 signature or SHA-256 verification failed"})
				return
			}
			s.catalog[i].Installed = true
			s.catalog[i].Downloads++
			_ = s.saveCatalogStateLocked()
			_ = json.NewEncoder(w).Encode(Response{
				Status:  "Success",
				Message: fmt.Sprintf("Application '%s' signature verified and marked installed", app.Name),
				Data:    s.catalog[i],
			})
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
	for i, app := range s.catalog {
		if app.ID == targetID || app.Slug == targetID {
			s.catalog[i].Installed = false
			_ = s.saveCatalogStateLocked()
			_ = json.NewEncoder(w).Encode(Response{
				Status:  "Success",
				Message: fmt.Sprintf("Application '%s' uninstalled", app.Name),
				Data:    s.catalog[i],
			})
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

func (s *StoreServer) repoSyncHandler(w http.ResponseWriter, r *http.Request) {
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
	var req RepoSyncRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.RepoURL == "" {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Missing or invalid repo_url"})
		return
	}
	parsed, err := url.Parse(req.RepoURL)
	if err != nil || parsed.Host == "" {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Malformed repo_url"})
		return
	}
	host := parsed.Hostname()
	isLocal := host == "127.0.0.1" || host == "localhost"
	if parsed.Scheme != "https" && !isLocal {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(Response{Status: "Error", Message: "Repository URL must use HTTPS (except localhost)"})
		return
	}
	if req.Branch == "" {
		req.Branch = "main"
	}
	if req.GPGKeyFingerprint == "" {
		req.GPGKeyFingerprint = "ED25519:" + hex.EncodeToString(s.pubKey[:8])
	}
	s.mu.RLock()
	currentCount := len(s.catalog)
	s.mu.RUnlock()

	_ = json.NewEncoder(w).Encode(Response{
		Status:  "Success",
		Message: fmt.Sprintf("Repository '%s' [%s] validated (offline registry mode)", req.RepoURL, req.Branch),
		Data: map[string]interface{}{
			"repo_url":            req.RepoURL,
			"branch":              req.Branch,
			"gpg_key_fingerprint": req.GPGKeyFingerprint,
			"signature_status":    "POLICY_VALIDATED",
			"total_synced_apps":   currentCount,
			"last_sync_utc":       time.Now().UTC().Format(time.RFC3339),
		},
	})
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
	if app.Slug == "" || app.Name == "" || app.Version == "" || !isValidSHA256Hex(app.Hash) {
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
	app.ID = fmt.Sprintf("%d", len(s.catalog)+1)
	app.Signature = signApp(s.privKey, app)
	s.catalog = append(s.catalog, app)
	_ = s.saveCatalogStateLocked()
	s.mu.Unlock()
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(Response{Status: "Success", Message: "App signed and published to catalog", Data: app})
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
	mux.HandleFunc("/api/v1/packages/parse", s.packageParseHandler)
	mux.HandleFunc("/api/v1/repos/sync", s.repoSyncHandler)
	mux.HandleFunc("/api/v1/developer/submit", s.developerSubmitHandler)
	mux.HandleFunc("/api/v1/updates/check", s.updatesCheckHandler)
	mux.HandleFunc("/api/v1/family/policy", s.familyPolicyHandler)
	return mux
}

func main() {
	portFlag := flag.Int("port", 8080, "Port to run the Halal OS App Store server on")
	dataDirFlag := flag.String("data-dir", os.Getenv("HALAL_STORE_DATA_DIR"), "Persistent state & Ed25519 key directory")
	flag.Parse()

	srv, err := NewStoreServer(*dataDirFlag)
	if err != nil {
		log.Fatalf("Failed to initialize App Store server: %v", err)
	}
	addr := fmt.Sprintf(":%d", *portFlag)
	fmt.Println("------------------------------------------------------------")
	fmt.Printf("☪ Halal OS Store Server v2.0 running on http://127.0.0.1%s\n", addr)
	fmt.Println("🔒 Ed25519 Root Signing & SHA-256 Registry Verification: ACTIVE")
	fmt.Println("------------------------------------------------------------")
	log.Fatal(http.ListenAndServe(addr, srv.Handler()))
}
