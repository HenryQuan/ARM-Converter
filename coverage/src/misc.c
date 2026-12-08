/* bitfields, unions, structs, atomics, misc */
typedef unsigned int u32;
typedef unsigned long long u64;

struct flags {
    unsigned a : 1;
    unsigned b : 3;
    unsigned c : 8;
    unsigned d : 20;
};

unsigned get_b(struct flags f) { return f.b; }
void set_c(struct flags *f, unsigned v) { f->c = v; }

union pun { float f; u32 u; };
u32 pun_f(float x) { union pun p; p.f = x; return p.u; }
float pun_u(u32 x) { union pun p; p.u = x; return p.f; }

struct node { struct node *next; int value; };
int list_sum(const struct node *n) {
    int s = 0;
    for (; n; n = n->next) s += n->value;
    return s;
}

struct node *list_rev(struct node *n) {
    struct node *prev = 0;
    while (n) { struct node *nx = n->next; n->next = prev; prev = n; n = nx; }
    return prev;
}

void atomic_add(u32 *p, u32 v) { __atomic_fetch_add(p, v, __ATOMIC_SEQ_CST); }
void atomic_sub(u32 *p, u32 v) { __atomic_fetch_sub(p, v, __ATOMIC_SEQ_CST); }
u32 atomic_load(const u32 *p) { return __atomic_load_n(p, __ATOMIC_ACQUIRE); }
void atomic_store(u32 *p, u32 v) { __atomic_store_n(p, v, __ATOMIC_RELEASE); }
int atomic_cas(u32 *p, u32 *old, u32 newv) {
    return __atomic_compare_exchange_n(p, old, newv, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
}

#if defined(__aarch64__)
u64 rdtsc_like(void) {
    u64 v;
    __asm__ __volatile__("mrs %0, cntvct_el0" : "=r"(v));
    return v;
}
#endif
