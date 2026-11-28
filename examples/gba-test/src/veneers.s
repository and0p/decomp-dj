@ Calls from Thumb code to the two ARM functions. An ARM7TDMI has no `blx`, so Thumb code
@ gets to ARM code through a `bx pc`. A linker can write these itself, but which
@ instructions it writes depends on the linker and its version, and so would the ROM.
    .syntax unified
    .section .text.veneers, "ax"

    .macro veneer name, target
    .thumb
    .global \name
    .type \name, %function
    .thumb_func
\name:
    bx      pc                      @ to ARM, two instructions on
    b       \name                   @ never runs: it fills the two bytes `bx pc` skips
    .arm
    ldr     pc, 1f
1:  .word   \target
    .size \name, . - \name
    .endm

    veneer  call_iwram_mix, iwram_mix
    veneer  call_on_b, on_b
