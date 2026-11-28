@ Generated from main.c by `build-rom.sh --compile` (clang 23.1.5): not edited by hand.
@ build-rom.sh assembles this file, so the ROM doesn't depend on the compiler.
	.syntax	unified
	.eabi_attribute	67, "2.09"	@ Tag_conformance
	.cpu	arm7tdmi
	.eabi_attribute	6, 2	@ Tag_CPU_arch
	.eabi_attribute	8, 1	@ Tag_ARM_ISA_use
	.eabi_attribute	9, 1	@ Tag_THUMB_ISA_use
	.eabi_attribute	34, 0	@ Tag_CPU_unaligned_access
	.eabi_attribute	17, 1	@ Tag_ABI_PCS_GOT_use
	.eabi_attribute	20, 1	@ Tag_ABI_FP_denormal
	.eabi_attribute	21, 0	@ Tag_ABI_FP_exceptions
	.eabi_attribute	23, 3	@ Tag_ABI_FP_number_model
	.eabi_attribute	24, 1	@ Tag_ABI_align_needed
	.eabi_attribute	25, 1	@ Tag_ABI_align_preserved
	.eabi_attribute	38, 1	@ Tag_ABI_FP_16bit_format
	.eabi_attribute	18, 4	@ Tag_ABI_PCS_wchar_t
	.eabi_attribute	26, 2	@ Tag_ABI_enum_size
	.eabi_attribute	14, 0	@ Tag_ABI_PCS_R9_use
	.file	"main.c"
	.text
	.globl	on_a                            @ -- Begin function on_a
	.p2align	2
	.type	on_a,%function
	.code	16
	.thumb_func
on_a:                                   @ @on_a
	.fnstart
@ %bb.0:
	movs	r1, r0
	movs	r2, #7
	ands	r2, r0
	ldr	r0, .LCPI0_0
	.p2align	2
	add	r2, pc
	ldrb	r2, [r2, #4]
	lsls	r2, r2, #1
.LCPI0_3:
	add	pc, r2
@ %bb.1:
	.p2align	2
.LJTI0_0:
	.byte	(.LBB0_2-(.LCPI0_3+4))/2
	.byte	(.LBB0_8-(.LCPI0_3+4))/2
	.byte	(.LBB0_4-(.LCPI0_3+4))/2
	.byte	(.LBB0_5-(.LCPI0_3+4))/2
	.byte	(.LBB0_3-(.LCPI0_3+4))/2
	.byte	(.LBB0_9-(.LCPI0_3+4))/2
	.byte	(.LBB0_6-(.LCPI0_3+4))/2
	.byte	(.LBB0_7-(.LCPI0_3+4))/2
	.p2align	1
.LBB0_2:
	ldr	r0, .LCPI0_2
	adds	r0, r1, r0
	bx	lr
.LBB0_3:
	lsls	r0, r1, #2
	bx	lr
.LBB0_4:
	ldr	r0, .LCPI0_1
	eors	r1, r0
	movs	r0, r1
	bx	lr
.LBB0_5:
	subs	r1, #99
	movs	r0, r1
	bx	lr
.LBB0_6:
	mvns	r0, r1
.LBB0_7:
	bx	lr
.LBB0_8:
	movs	r0, #3
	muls	r0, r1, r0
	bx	lr
.LBB0_9:
	lsrs	r0, r1, #1
	bx	lr
	.p2align	2
@ %bb.10:
.LCPI0_0:
	.long	134217729                       @ 0x8000001
.LCPI0_1:
	.long	3735928559                      @ 0xdeadbeef
.LCPI0_2:
	.long	19088743                        @ 0x1234567
.Lfunc_end0:
	.size	on_a, .Lfunc_end0-on_a
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_b                            @ -- Begin function on_b
	.p2align	2
	.type	on_b,%function
	.code	32
on_b:                                   @ @on_b
	.fnstart
@ %bb.0:
	ldr	r1, .LCPI1_0
	cmp	r0, #1000
	movls	r1, #7
	add	r0, r1, r0
	bx	lr
	.p2align	2
@ %bb.1:
.LCPI1_0:
	.long	4294966296                      @ 0xfffffc18
.Lfunc_end1:
	.size	on_b, .Lfunc_end1-on_b
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_start                        @ -- Begin function on_start
	.p2align	2
	.type	on_start,%function
	.code	16
	.thumb_func
on_start:                               @ @on_start
	.fnstart
@ %bb.0:
	ldr	r0, .LCPI2_0
	movs	r1, #0
	str	r1, [r0]
	movs	r0, #5
	lsls	r0, r0, #24
	strh	r1, [r0]
	bx	lr
	.p2align	2
@ %bb.1:
.LCPI2_0:
	.long	score
.Lfunc_end2:
	.size	on_start, .Lfunc_end2-on_start
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_direction                    @ -- Begin function on_direction
	.p2align	2
	.type	on_direction,%function
	.code	16
	.thumb_func
on_direction:                           @ @on_direction
	.fnstart
@ %bb.0:
	.save	{r4, lr}
	push	{r4, lr}
	cmp	r0, #0
	beq	.LBB3_2
@ %bb.1:
	ldr	r1, .LCPI3_1
	b	.LBB3_3
.LBB3_2:
	ldr	r1, .LCPI3_0
.LBB3_3:
	ldr	r4, .LCPI3_2
	ldr	r0, [r4]
	bl	call_iwram_mix
	str	r0, [r4]
	pop	{r4}
	pop	{r0}
	bx	r0
	.p2align	2
@ %bb.4:
.LCPI3_0:
	.long	305419896                       @ 0x12345678
.LCPI3_1:
	.long	1437226410                      @ 0x55aa55aa
.LCPI3_2:
	.long	score
.Lfunc_end3:
	.size	on_direction, .Lfunc_end3-on_direction
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	main                            @ -- Begin function main
	.p2align	2
	.type	main,%function
	.code	16
	.thumb_func
main:                                   @ @main
	.fnstart
@ %bb.0:
	.pad	#8
	sub	sp, #8
	ldr	r5, .LCPI4_0
	subs	r0, r5, #6
	movs	r1, #0
	strh	r1, [r0]
	ldr	r7, .LCPI4_4
	movs	r0, #5
	lsls	r6, r0, #24
	movs	r0, #16
	str	r0, [sp, #4]                    @ 4-byte Spill
	b	.LBB4_2
.LBB4_1:                                @   in Loop: Header=BB4_2 Depth=1
	ldr	r0, [r7]
	lsls	r0, r0, #29
	lsrs	r0, r0, #28
	ldr	r1, .LCPI4_5
	ldrh	r0, [r1, r0]
	strh	r0, [r6]
.LBB4_2:                                @ =>This Loop Header: Depth=1
                                        @     Child Loop BB4_3 Depth 2
	ldrh	r0, [r5]
	cmp	r0, #159
	bhi	.LBB4_2
.LBB4_3:                                @   Parent Loop BB4_2 Depth=1
                                        @ =>  This Inner Loop Header: Depth=2
	ldrh	r0, [r5]
	cmp	r0, #160
	blo	.LBB4_3
@ %bb.4:                                @   in Loop: Header=BB4_2 Depth=1
	ldr	r1, .LCPI4_1
	ldr	r0, [r1]
	adds	r0, r0, #1
	str	r0, [r1]
	ldr	r0, .LCPI4_2
	ldrh	r4, [r0]
	ldr	r0, .LCPI4_3
	eors	r4, r0
	lsls	r0, r4, #31
	beq	.LBB4_6
@ %bb.5:                                @   in Loop: Header=BB4_2 Depth=1
	ldr	r0, [r7]
	bl	on_a
	str	r0, [r7]
.LBB4_6:                                @   in Loop: Header=BB4_2 Depth=1
	lsls	r0, r4, #30
	bpl	.LBB4_8
@ %bb.7:                                @   in Loop: Header=BB4_2 Depth=1
	ldr	r0, [r7]
	bl	call_on_b
	str	r0, [r7]
.LBB4_8:                                @   in Loop: Header=BB4_2 Depth=1
	lsls	r0, r4, #28
	bpl	.LBB4_10
@ %bb.9:                                @   in Loop: Header=BB4_2 Depth=1
	bl	on_start
.LBB4_10:                               @   in Loop: Header=BB4_2 Depth=1
	lsls	r0, r4, #26
	lsrs	r0, r0, #30
	beq	.LBB4_1
@ %bb.11:                               @   in Loop: Header=BB4_2 Depth=1
	ldr	r0, [sp, #4]                    @ 4-byte Reload
	ands	r4, r0
	movs	r0, r4
	bl	on_direction
	b	.LBB4_1
	.p2align	2
@ %bb.12:
.LCPI4_0:
	.long	67108870                        @ 0x4000006
.LCPI4_1:
	.long	frames
.LCPI4_2:
	.long	67109168                        @ 0x4000130
.LCPI4_3:
	.long	1023                            @ 0x3ff
.LCPI4_4:
	.long	score
.LCPI4_5:
	.long	colors
.Lfunc_end4:
	.size	main, .Lfunc_end4-main
	.cantunwind
	.fnend
                                        @ -- End function
	.type	score,%object                   @ @score
	.bss
	.globl	score
	.p2align	2, 0x0
score:
	.long	0                               @ 0x0
	.size	score, 4

	.type	colors,%object                  @ @colors
	.section	.rodata.str2.2,"aMS",%progbits,2
	.p2align	1, 0x0
colors:
	.short	31                              @ 0x1f
	.short	992                             @ 0x3e0
	.short	31744                           @ 0x7c00
	.short	1023                            @ 0x3ff
	.short	32736                           @ 0x7fe0
	.short	31775                           @ 0x7c1f
	.short	32767                           @ 0x7fff
	.short	0                               @ 0x0
	.size	colors, 16

	.type	frames,%object                  @ @frames
	.bss
	.globl	frames
	.p2align	2, 0x0
frames:
	.long	0                               @ 0x0
	.size	frames, 4

	.section	".note.GNU-stack","",%progbits
	.addrsig
	.addrsig_sym score
	.addrsig_sym frames
	.eabi_attribute	30, 1	@ Tag_ABI_optimization_goals
