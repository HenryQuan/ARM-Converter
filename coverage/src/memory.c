/* loads, stores, struct copies, simple libc-style loops */
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;

struct pair { int a; int b; };
struct big { long a, b, c, d; };

int load_i(const int *p) { return *p; }
long load_l(const long *p) { return *p; }
u8 load_b(const u8 *p) { return *p; }
u16 load_h(const u16 *p) { return *p; }
void store_i(int *p, int v) { *p = v; }
void store_b(u8 *p, u8 v) { *p = v; }
void store_h(u16 *p, u16 v) { *p = v; }

int load_off(const int *p, int i) { return p[i]; }
int load_off2(const int *p, int i) { return p[i + 4]; }
void store_off(int *p, int i, int v) { p[i + 2] = v; }

struct pair make_pair(int a, int b) { struct pair p; p.a = a; p.b = b; return p; }
struct big copy_big(struct big b) { return b; }

int sum_array(const int *p, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += p[i];
    return s;
}

void fill_bytes(u8 *p, int n, u8 v) {
    for (int i = 0; i < n; i++) p[i] = v;
}

void copy_bytes(u8 *dst, const u8 *src, int n) {
    for (int i = 0; i < n; i++) dst[i] = src[i];
}

void copy_words(u32 *dst, const u32 *src, int n) {
    for (int i = 0; i < n; i++) dst[i] = src[i];
}

int str_len(const char *s) {
    const char *p = s;
    while (*p) p++;
    return (int)(p - s);
}

int str_cmp(const char *a, const char *b) {
    while (*a && *a == *b) { a++; b++; }
    return (int)(u8)*a - (int)(u8)*b;
}

const char *str_chr(const char *s, int c) {
    while (*s && *s != (char)c) s++;
    return *s == (char)c ? s : 0;
}

void swap(long *a, long *b) { long t = *a; *a = *b; *b = t; }

int load_post(int *p) { return *p++; }

long long packed(const u64 *p) { return (long long)*p; }
