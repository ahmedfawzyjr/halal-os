package main

import (
	"bytes"
	"html/template"
	"net/http"
	"net/url"
	"strings"
)

var signInPage = template.Must(template.New("signin").Parse(`<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>تسجيل الدخول إلى {{.App}}</title>
<style>
body{font-family:system-ui,sans-serif;max-width:24rem;margin:3rem auto;padding:0 1rem;line-height:1.6;color:#1b1b1b;background:#fff}
label{display:block;margin-top:1rem}
input{width:100%;padding:.6rem;font-size:1rem;box-sizing:border-box;border:1px solid #767676;border-radius:.4rem}
button{margin-top:1rem;padding:.6rem 1.2rem;font-size:1rem;border-radius:.4rem;border:1px solid #0b6b4f;background:#fff;color:#0b6b4f}
button.main{background:#0b6b4f;color:#fff}
.error{color:#a40000}
</style>
</head>
<body>
<h1>سحابة حلال</h1>
<p>يطلب تطبيق <strong>{{.App}}</strong> تسجيل دخولك. ستعود بعدها إلى <bdi dir="ltr">{{.ReturnTo}}</bdi>.</p>
<p>سيعرف التطبيق:</p>
<ul>{{range .Shares}}<li>{{.}}</li>{{end}}</ul>
{{if .Error}}<p class="error" role="alert" dir="auto">{{.Error}}</p>{{end}}
<form method="post" action="{{.Action}}">
{{range $k, $v := .Hidden}}<input type="hidden" name="{{$k}}" value="{{$v}}">
{{end}}{{if .User}}<p>أنت مسجل باسم <strong dir="auto">{{.User}}</strong>.</p>
{{else}}<label for="u">اسم المستخدم</label><input id="u" name="username" autocomplete="username" required autofocus>
<label for="p">كلمة المرور</label><input id="p" name="password" type="password" autocomplete="current-password" required>
<label for="t">رمز التحقق (إن كان مفعلا)</label><input id="t" name="totp_code" inputmode="numeric" autocomplete="one-time-code">
{{end}}<button class="main" name="action" value="allow">موافقة ومتابعة</button>
<button name="action" value="deny" formnovalidate>رفض</button>
</form>
</body>
</html>
`))

// renderSignIn shows the sign-in form, or only the consent question when user is already signed in.
func (s *CloudServer) renderSignIn(w http.ResponseWriter, status int, a authzRequest, user, csrf, problem string) error {
	back, _ := url.Parse(a.redirectURI)
	target, returnTo := back.Scheme+":", back.Scheme+":"
	if back.Host != "" {
		target, returnTo = back.Scheme+"://"+back.Host, back.Host
	}
	shares := []string{"رقم ثابت يميز حسابك"}
	if contains(a.scopes, "profile") {
		shares = append(shares, "اسم المستخدم والاسم المعروض واللغة والمنطقة الزمنية")
	}
	if contains(a.scopes, "email") {
		shares = append(shares, "بريدك الإلكتروني")
	}
	hidden := map[string]string{"response_type": "code", "client_id": a.client.ID, "redirect_uri": a.redirectURI, "scope": strings.Join(a.scopes, " "),
		"state": a.state, "nonce": a.nonce, "code_challenge": a.challenge, "code_challenge_method": "S256"}
	if csrf != "" {
		hidden["csrf"] = csrf
	}
	var page bytes.Buffer
	if err := signInPage.Execute(&page, map[string]interface{}{"App": a.client.Name, "ReturnTo": returnTo, "Shares": shares, "Error": problem,
		"Action": oidcBase + "authorize", "Hidden": hidden, "User": user}); err != nil {
		return err
	}
	h := w.Header()
	h.Set("Content-Type", "text/html; charset=utf-8")
	h.Set("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self' "+target)
	h.Set("X-Frame-Options", "DENY")
	h.Set("X-Content-Type-Options", "nosniff")
	h.Set("Referrer-Policy", "same-origin") // no-referrer would make browsers send "Origin: null" with the form
	w.WriteHeader(status)
	_, err := page.WriteTo(w)
	return err
}
