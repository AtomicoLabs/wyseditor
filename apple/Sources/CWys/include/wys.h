#ifndef WYS_H
#define WYS_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct WysSession WysSession;

char *wys_roundtrip(const char *json);
void wys_string_free(char *ptr);
WysSession *wys_session_new(const char *json);
void wys_session_free(WysSession *session);
char *wys_session_apply(WysSession *session, const char *command);
char *wys_session_state(WysSession *session);
char *wys_export(WysSession *session, const char *kind);
char *wys_import(const char *kind, const char *input);

#ifdef __cplusplus
}
#endif

#endif
