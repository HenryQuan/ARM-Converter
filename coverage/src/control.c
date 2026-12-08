/* branches, switches, recursion, indirect calls, loops */

int count_down(int n) {
    int c = 0;
    while (n > 0) { c++; n--; }
    return c;
}

int count_up(int n) {
    int c = 0;
    for (int i = 0; i < n; i++) c += i;
    return c;
}

int do_while(int n) {
    int c = 0;
    do { c += n; n--; } while (n);
    return c;
}

int dense_switch(int x) {
    switch (x) {
    case 0: return 10;
    case 1: return 20;
    case 2: return 30;
    case 3: return 40;
    case 4: return 50;
    default: return -1;
    }
}

int sparse_switch(int x) {
    switch (x) {
    case 1: return 2;
    case 10: return 20;
    case 100: return 200;
    case 1000: return 2000;
    default: return 0;
    }
}

int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

int ack(int m, int n) {
    if (m == 0) return n + 1;
    if (n == 0) return ack(m - 1, 1);
    return ack(m - 1, ack(m, n - 1));
}

typedef int (*binop)(int, int);
int apply(binop f, int a, int b) { return f(a, b); }

int branchy(int a, int b, int c) {
    if (a > b && b > c) return 1;
    if (a == b || b == c) return 2;
    if (!a) return 3;
    return 4;
}

int ternary_chain(int x) {
    return x < 0 ? -1 : x == 0 ? 0 : x < 10 ? 1 : x < 100 ? 2 : 3;
}

int loop_break(int n) {
    int s = 0;
    for (int i = 0; ; i++) {
        if (i >= n) break;
        if (i & 1) continue;
        s += i;
    }
    return s;
}

int goto_cleanup(int n) {
    int r = 0;
    if (n < 0) goto out;
    r = n * 2;
out:
    return r;
}

void fb(int n) {
    if (n % 3 == 0) { }
    else if (n % 5 == 0) { }
    else if (n % 7 == 0) { }
}

int sel(int a, int b, int c) { return a ? b : c; }
