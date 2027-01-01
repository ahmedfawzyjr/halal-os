package main

import (
	"net/http"
	"strings"
)

// isUpload names the only requests whose body is a file, limited by quota instead of the JSON ceiling.
func isUpload(r *http.Request) bool {
	return r.Method == http.MethodPut && (r.URL.Path == "/api/v1/files" ||
		(strings.HasPrefix(r.URL.Path, "/api/v1/files/") && strings.HasSuffix(r.URL.Path, "/content")))
}

// userRoutes need a bearer token.
func (s *CloudServer) userRoutes() map[string]userHandler {
	return map[string]userHandler{
		"PUT /api/v1/files":                                 s.fileUpload,
		"GET /api/v1/files":                                 s.fileList,
		"GET /api/v1/files/changes":                         s.fileChangesFeed,
		"GET /api/v1/files/{id}":                            s.fileInfo,
		"PATCH /api/v1/files/{id}":                          s.fileRename,
		"DELETE /api/v1/files/{id}":                         s.fileDelete,
		"GET /api/v1/files/{id}/content":                    s.fileDownload,
		"PUT /api/v1/files/{id}/content":                    s.fileReplace,
		"POST /api/v1/files/{id}/shares":                    s.fileShare,
		"DELETE /api/v1/files/{id}/shares":                  s.fileUnshare,
		"POST /api/v1/files/{id}/links":                     s.linkCreate,
		"GET /api/v1/files/{id}/links":                      s.linkList,
		"DELETE /api/v1/files/{id}/links/{link}":            s.linkRevoke,
		"GET /api/v1/storage/usage":                         s.storageUsage,
		"POST /api/v1/documents":                            s.docCreate,
		"GET /api/v1/documents":                             s.docList,
		"GET /api/v1/documents/{id}":                        s.docGet,
		"PUT /api/v1/documents/{id}":                        s.docUpdate,
		"DELETE /api/v1/documents/{id}":                     s.docDelete,
		"GET /api/v1/documents/{id}/revisions":              s.docHistory,
		"GET /api/v1/documents/{id}/revisions/{rev}":        s.docRevision,
		"POST /api/v1/documents/{id}/shares":                s.docShare,
		"DELETE /api/v1/documents/{id}/shares":              s.docUnshare,
		"GET /api/v1/bookmarks":                             s.bookmarksGet,
		"POST /api/v1/bookmarks/sync":                       s.bookmarksSync,
		"GET /api/v1/vault":                                 s.vaultGet,
		"PUT /api/v1/vault":                                 s.vaultPut,
		"DELETE /api/v1/vault":                              s.vaultDelete,
		"GET /api/v1/vault/versions":                        s.vaultVersions,
		"GET /api/v1/vault/versions/{version}":              s.vaultGetVersion,
		"POST /api/v1/backups":                              s.backupCreate,
		"GET /api/v1/backups":                               s.backupList,
		"GET /api/v1/backups/schedule":                      s.scheduleGet,
		"PUT /api/v1/backups/schedule":                      s.schedulePut,
		"POST /api/v1/backups/restore-key":                  s.backupRestoreKey,
		"POST /api/v1/backups/import":                       s.backupImport,
		"GET /api/v1/backups/{id}":                          s.backupGet,
		"DELETE /api/v1/backups/{id}":                       s.backupDelete,
		"POST /api/v1/backups/{id}/restore":                 s.backupRestore,
		"GET /api/v1/profile":                               s.profileGet,
		"PATCH /api/v1/profile":                             s.profilePatch,
		"GET /api/v1/users/{name}":                          s.userLookup,
		"GET /api/v1/users/{name}/keys":                     s.keysClaim,
		"PUT /api/v1/keys":                                  s.keysPut,
		"POST /api/v1/auth/password":                        s.passwordChange,
		"POST /api/v1/auth/recovery/codes":                  s.recoveryCodes,
		"POST /api/v1/auth/devices":                         s.deviceAdd,
		"GET /api/v1/auth/devices":                          s.deviceList,
		"DELETE /api/v1/auth/devices/{id}":                  s.deviceDelete,
		"POST /api/v1/auth/email/request":                   s.emailVerifyRequest,
		"POST /api/v1/auth/email/verify":                    s.emailVerifyConfirm,
		"POST /api/v1/accounts":                             s.teamCreate,
		"GET /api/v1/accounts":                              s.teamList,
		"GET /api/v1/accounts/{id}":                         s.teamGet,
		"DELETE /api/v1/accounts/{id}":                      s.teamDelete,
		"POST /api/v1/accounts/{id}/invitations":            s.teamInvite,
		"DELETE /api/v1/accounts/{id}/invitations/{invite}": s.inviteCancel,
		"PUT /api/v1/accounts/{id}/members/{name}":          s.memberRole,
		"DELETE /api/v1/accounts/{id}/members/{name}":       s.memberRemove,
		"GET /api/v1/invitations":                           s.inviteList,
		"POST /api/v1/invitations/{id}/accept":              s.inviteAnswer(true),
		"POST /api/v1/invitations/{id}/decline":             s.inviteAnswer(false),
		"GET /api/v1/privacy/settings":                      s.privacyGet,
		"PATCH /api/v1/privacy/settings":                    s.privacyPatch,
		"GET /api/v1/privacy/data":                          s.privacyInventory,
		"GET /api/v1/privacy/activity":                      s.auditGet,
		"GET /api/v1/privacy/export":                        s.privacyExport,
		"POST /api/v1/privacy/delete-account":               s.accountDelete,
		"GET /api/v1/messages/{id}/attachments/{file}":      s.messageAttachment,
		"POST /api/v1/chats":                                s.chatCreate,
		"GET /api/v1/chats":                                 s.chatList,
		"GET /api/v1/chats/{id}":                            s.chatGet,
		"DELETE /api/v1/chats/{id}":                         s.chatDelete,
		"POST /api/v1/chats/{id}/members":                   s.chatMemberAdd,
		"DELETE /api/v1/chats/{id}/members/{name}":          s.chatMemberRemove,
		"POST /api/v1/chats/{id}/messages":                  s.chatSend,
		"GET /api/v1/chats/{id}/messages":                   s.chatMessages,
		"GET /api/v1/chats/{id}/attachments/{file}":         s.chatAttachment,
		"POST /api/v1/calls":                                s.callCreate,
		"GET /api/v1/calls":                                 s.callList,
		"GET /api/v1/calls/ice-servers":                     s.iceServers,
		"POST /api/v1/calls/{id}/join":                      s.callJoin,
		"POST /api/v1/calls/{id}/leave":                     s.callLeave,
		"POST /api/v1/calls/{id}/signals":                   s.callSignal,
		"GET /api/v1/calls/{id}/signals":                    s.callSignals,
		"POST /api/v1/oidc/clients":                         s.oidcClientCreate,
		"GET /api/v1/oidc/clients":                          s.oidcClientList,
		"DELETE /api/v1/oidc/clients/{id}":                  s.oidcClientDelete,
		"GET /api/v1/oidc/grants":                           s.oidcGrantList,
		"DELETE /api/v1/oidc/grants/{id}":                   s.oidcGrantRevoke,
	}
}

// publicRoutes check their own credentials: a link token, a recovery code, a signature or an OAuth code.
func (s *CloudServer) publicRoutes() map[string]publicHandler {
	return map[string]publicHandler{
		"GET " + sharePrefix + "{token}":           s.linkOpen,
		"POST /api/v1/auth/recovery":               s.accountRecover,
		"POST /api/v1/auth/passwordless/challenge": s.passwordlessChallenge,
		"POST /api/v1/auth/passwordless/login":     s.passwordlessLogin,
		"GET /.well-known/openid-configuration":    s.oidcDiscovery,
		"GET " + oidcBase + "jwks":                 s.oidcJWKS,
		"GET " + oidcBase + "authorize":            s.authorizeGet,
		"POST " + oidcBase + "authorize":           s.authorizePost,
		"POST " + oidcBase + "token":               s.oidcToken,
		"GET " + oidcBase + "userinfo":             s.oidcUserinfo,
		"POST " + oidcBase + "userinfo":            s.oidcUserinfo,
		"POST " + oidcBase + "logout":              s.oidcLogout,
	}
}

// routes registers everything beyond the original endpoints in main.go.
func (s *CloudServer) routes(mux *http.ServeMux) {
	for pattern, h := range s.userRoutes() {
		mux.HandleFunc(pattern, s.authed(h))
	}
	for pattern, h := range s.publicRoutes() {
		mux.HandleFunc(pattern, s.public(h))
	}
}
