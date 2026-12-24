// quit_check.sh's: loaded before Godot (LD_PRELOAD), it has Linux let go of the engine's library when Godot closes it,
// as the headset does. (There Rust's thread-locals aren't the system's. Here glibc keeps a library in memory whose
// thread-locals are still to be let go, and a thread still at work in it lives on.) From then on nothing of it can be
// read or run for HOLD seconds, and each thread that tries is named and stopped. Printed: "LIBRARY GONE <ms>", the time,
// or "LIBRARY KEPT" when the engine asked for it to stay (threads.rs, stay_loaded()); "FELL <thread>" (one without a
// name of its own has the program's).
#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <time.h>
#include <unistd.h>

#define NAME "eternal_return_godot"
#define HOLD 3

static struct { void *at; size_t size; } parts[16];
static int count;

static int find_parts(struct dl_phdr_info *library, size_t size, void *data) {
    (void)size, (void)data;
    if (!library->dlpi_name || !strstr(library->dlpi_name, NAME)) return 0;
    for (int k = 0; k < library->dlpi_phnum && count < 16; k++) {
        const ElfW(Phdr) *part = &library->dlpi_phdr[k];
        if (part->p_type != PT_LOAD) continue;
        size_t from = (library->dlpi_addr + part->p_vaddr) & ~4095ul;
        size_t to = (library->dlpi_addr + part->p_vaddr + part->p_memsz + 4095) & ~4095ul;
        parts[count].at = (void *)from;
        parts[count++].size = to - from;
    }
    return 1;
}

static void fell(int signal) {
    (void)signal;
    char thread[17] = {0}, line[32];
    prctl(PR_GET_NAME, thread);
    int length = snprintf(line, sizeof line, "FELL %s\n", thread);
    if (write(2, line, length) < 0) _exit(1);
    for (;;) pause();
}

int dlclose(void *handle) {
    int (*close_library)(void *) = (int (*)(void *))dlsym(RTLD_NEXT, "dlclose");
    struct link_map *library = NULL;
    dlinfo(handle, RTLD_DI_LINKMAP, &library);
    if (!library || !library->l_name || !strstr(library->l_name, NAME)) return close_library(handle);
    dl_iterate_phdr(find_parts, NULL);
    int closed = close_library(handle);
    // (closed once more: it's an error, unless it was opened twice)
    if (!close_library(handle)) {
        fprintf(stderr, "LIBRARY KEPT\n");
        return closed;
    }
    signal(SIGSEGV, fell);
    signal(SIGBUS, fell);
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    fprintf(stderr, "LIBRARY GONE %lld\n", now.tv_sec * 1000ll + now.tv_nsec / 1000000);
    for (int k = 0; k < count; k++) mprotect(parts[k].at, parts[k].size, PROT_NONE);
    sleep(HOLD);
    // (the process's own end would run into it too: glibc has it on its lists)
    _exit(0);
}
