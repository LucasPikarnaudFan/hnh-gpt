// La boucle des objets de l'etape 78, un peu en avance : rien que des lectures et des prefetch.
// Appelee a la place de `xor eax, eax ; cmp r13d, ebp`, qu'elle refait avant de rendre la main.
// Tenus par la boucle : rsi (le contexte), r13d (l'indice), ebp et r15d (premiere liste, total), r12d (l'image).
// Libres a cet endroit, car la boucle les ecrit avant de les lire : rax, rcx, rdx, rdi, r14 et les indicateurs.
// Aucune autre case n'est touchee, la pile non plus : une lecture refusee repart de `larp_avance_rayons_a`.
.section .text,"xr"
.macro OBJET avance, sinon
    lea edx, [r13 + \avance]
    cmp edx, r15d
    jae \sinon
    xor eax, eax
    xor r14d, r14d
    mov ecx, ebp
    cmp edx, ebp
    setb al
    cmovb ecx, r14d
    shl eax, 4
    sub edx, ecx
    mov rdi, qword ptr [rsi + rax + 0xa0]
    lea rdx, [rdx + rdx*2]
    mov rcx, qword ptr [rdi + rdx*8]
    test rcx, rcx
    je \sinon
.endm
// Les memes refus que la boucle, et les genres d'objets qui prennent un autre chemin.
.macro GARDE sinon
    cmp dword ptr [rcx + 0x10], r12d
    jne \sinon
    cmp dword ptr [rcx + 0xc0], -1
    je \sinon
    movzx eax, byte ptr [rcx + 0x138]
    cmp eax, 0x1f
    ja \sinon
    mov edx, 0x2212103
    bt edx, eax
    jb \sinon
.endm
.p2align 6
.def larp_avance_rayons; .scl 2; .type 32; .endef
.globl larp_avance_rayons
larp_avance_rayons:
    cmp byte ptr [rip + larp_avance_coupee], 0
    jne larp_avance_rayons_a
    test r13d, r13d
    jne larp_avance_rayons_de
    mov eax, r15d
    lock add qword ptr [rip + larp_avance_objets], rax
    lock add qword ptr [rip + larp_avance_tours], 1
.globl larp_avance_rayons_de
larp_avance_rayons_de:
    OBJET 9, 2f
    prefetcht0 byte ptr [rcx]
    prefetcht0 byte ptr [rcx + 0xc0]
    prefetcht0 byte ptr [rcx + 0x138]
2:
    OBJET 6, 3f
    GARDE 3f
    prefetcht0 byte ptr [rcx + 0x228]
    prefetcht0 byte ptr [rcx + 0x298]
    prefetcht0 byte ptr [rcx + 0x2e0]
    mov rax, qword ptr [rcx + 0x110]
    prefetcht0 byte ptr [rax + 0x18]
    mov rax, qword ptr [rcx + 8]
    prefetcht0 byte ptr [rax + 0x50]
3:
    OBJET 4, 4f
    GARDE 4f
    mov rax, qword ptr [rcx + 0x298]
    prefetcht0 byte ptr [rax + 0x20]
    cmp dword ptr [rcx + 0x228], 2
    jb 5f
    prefetcht0 byte ptr [rax + 0x60]
5:
    mov rax, qword ptr [rcx + 8]
    test rax, rax
    je 4f
    mov rax, qword ptr [rax + 0x50]
    prefetcht0 byte ptr [rax]
4:
    OBJET 3, 6f
    GARDE 6f
    mov rax, qword ptr [rcx + 8]
    test rax, rax
    je 6f
    mov rax, qword ptr [rax + 0x50]
    test rax, rax
    je 6f
    mov rax, qword ptr [rax]
    prefetcht0 byte ptr [rax]
6:
    OBJET 2, larp_avance_rayons_a
    GARDE larp_avance_rayons_a
    mov rax, qword ptr [rcx + 8]
    test rax, rax
    je larp_avance_rayons_a
    mov rax, qword ptr [rax + 0x50]
    test rax, rax
    je larp_avance_rayons_a
    mov rax, qword ptr [rax]
    test rax, rax
    je larp_avance_rayons_a
    mov rax, qword ptr [rax]
    prefetcht0 byte ptr [rax + 0x31]
.globl larp_avance_rayons_a
larp_avance_rayons_a:
    xor eax, eax
    cmp r13d, ebp
    ret
.data
.p2align 6
.globl larp_avance_tours
larp_avance_tours: .quad 0
.globl larp_avance_objets
larp_avance_objets: .quad 0
.globl larp_avance_coupee
larp_avance_coupee: .byte 0
.p2align 6
.text
