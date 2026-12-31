//! Builds Microsoft's WebView2 loader into the app, so it's a single file. Their library is made for Microsoft's compiler, and this adds the few small things it expects from it. With that compiler none of this is needed.
use std::ffi::c_void;

#[link(name = "WebView2LoaderStatic", kind = "static")]
extern "system" { fn CreateCoreWebView2EnvironmentWithOptions(); fn GetAvailableCoreWebView2BrowserVersionString(); fn CompareBrowserVersions(); }
// Asking for these here makes the linker take them from the library above, before it gets to the one that needs a DLL.
#[used]
static LOADER: [unsafe extern "system" fn(); 3] = [CreateCoreWebView2EnvironmentWithOptions, GetAvailableCoreWebView2BrowserVersionString, CompareBrowserVersions];

extern "C" { fn malloc(n: usize) -> *mut c_void; fn free(p: *mut c_void); }

// `new` and `delete`, calls through a pointer, the stack check, and statics that are set up on first use.
// `_Init_thread_header` gives the first caller -1 and makes the others wait. The thread's epoch never moves on, so every use asks it again, which costs next to nothing.
std::arch::global_asm!(r#"
    .text
    .globl "??2@YAPEAX_KAEBUnothrow_t@std@@@Z"
"??2@YAPEAX_KAEBUnothrow_t@std@@@Z":
    .globl "??_U@YAPEAX_K@Z"
"??_U@YAPEAX_K@Z":
    jmp {malloc}
    .globl "??3@YAXPEAX_K@Z"
"??3@YAXPEAX_K@Z":
    .globl "??_V@YAXPEAX@Z"
"??_V@YAXPEAX@Z":
    jmp {free}
aimlock_call:
    jmp rax
    .globl __security_check_cookie
__security_check_cookie:
    cmp rcx, qword ptr [rip + __security_cookie]
    jne 1f
    ret
1:  mov ecx, 2
    int 0x29
    .globl _Init_thread_header
_Init_thread_header:
    mov edx, -1
2:  xor eax, eax
    lock cmpxchg dword ptr [rcx], edx
    je 3f
    cmp eax, -1
    jne 3f
    pause
    jmp 2b
3:  ret
    .globl _Init_thread_footer
_Init_thread_footer:
    mov dword ptr [rcx], 0x80000001
    ret
    .data
    .p2align 3
    .globl __guard_dispatch_icall_fptr
__guard_dispatch_icall_fptr: .quad aimlock_call
    .globl __security_cookie
__security_cookie: .quad 0x00002b992ddfa232
    .globl "?nothrow@std@@3Unothrow_t@1@B"
"?nothrow@std@@3Unothrow_t@1@B": .quad 0
    .section .tls$,"dw"
    .p2align 2
    .globl _Init_thread_epoch
_Init_thread_epoch: .long 0x80000000
    .text
"#, malloc = sym malloc, free = sym free);
