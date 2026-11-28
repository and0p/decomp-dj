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
	.file	0 "/Users/andrew/Source/decomp-dj/examples/gba-test" "/Users/andrew/Source/decomp-dj/examples/gba-test/src/main.c" md5 0x65f4c2d6cef74d75da34f564b650c926
	.file	1 "src" "main.c" md5 0x65f4c2d6cef74d75da34f564b650c926
	.file	2 "/opt/homebrew/Cellar/llvm/23.1.5/lib/clang/23/include" "stdint.h" md5 0xe0d709cfd45c240304ff650668138b52
	.text
	.globl	on_a                            @ -- Begin function on_a
	.p2align	2
	.type	on_a,%function
	.code	16
	.thumb_func
on_a:                                   @ @on_a
.Lfunc_begin0:
	.loc	1 25 0                          @ src/main.c:25:0
	.fnstart
	.cfi_sections .debug_frame
	.cfi_startproc
@ %bb.0:
	@DEBUG_VALUE: on_a:x <- $r0
	movs	r1, r0
.Ltmp0:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 26 15 prologue_end            @ src/main.c:26:15
	movs	r2, #7
	ands	r2, r0
	ldr	r0, .LCPI0_0
	.loc	1 26 5 is_stmt 0                @ src/main.c:26:5
	.p2align	2
	add	r2, pc
	ldrb	r2, [r2, #4]
	lsls	r2, r2, #1
.LCPI0_3:
	add	pc, r2
.Ltmp1:
@ %bb.1:
	.loc	1 0 5                           @ src/main.c:0:5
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
.Ltmp2:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 27 22 is_stmt 1               @ src/main.c:27:22
	ldr	r0, .LCPI0_2
	adds	r0, r1, r0
.Ltmp3:
	.loc	1 36 1                          @ src/main.c:36:1
	bx	lr
.Ltmp4:
.LBB0_3:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 31 22                         @ src/main.c:31:22
	lsls	r0, r1, #2
.Ltmp5:
	.loc	1 36 1                          @ src/main.c:36:1
	bx	lr
.Ltmp6:
.LBB0_4:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 29 22                         @ src/main.c:29:22
	ldr	r0, .LCPI0_1
	eors	r1, r0
.Ltmp7:
	.loc	1 0 22 is_stmt 0                @ src/main.c:0:22
	movs	r0, r1
.Ltmp8:
	.loc	1 36 1 is_stmt 1                @ src/main.c:36:1
	bx	lr
.LBB0_5:
.Ltmp9:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 30 22                         @ src/main.c:30:22
	subs	r1, #99
.Ltmp10:
	.loc	1 0 22 is_stmt 0                @ src/main.c:0:22
	movs	r0, r1
.Ltmp11:
	.loc	1 36 1 is_stmt 1                @ src/main.c:36:1
	bx	lr
.LBB0_6:
.Ltmp12:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 33 20                         @ src/main.c:33:20
	mvns	r0, r1
.Ltmp13:
.LBB0_7:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 36 1                          @ src/main.c:36:1
	bx	lr
.Ltmp14:
.LBB0_8:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 28 22                         @ src/main.c:28:22
	movs	r0, #3
	muls	r0, r1, r0
.Ltmp15:
	.loc	1 36 1                          @ src/main.c:36:1
	bx	lr
.Ltmp16:
.LBB0_9:
	@DEBUG_VALUE: on_a:x <- $r1
	.loc	1 32 22                         @ src/main.c:32:22
	lsrs	r0, r1, #1
.Ltmp17:
	.loc	1 36 1                          @ src/main.c:36:1
	bx	lr
.Ltmp18:
	.loc	1 0 1 is_stmt 0                 @ :0:1
.Ltmp19:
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
	.cfi_endproc
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_b                            @ -- Begin function on_b
	.p2align	2
	.type	on_b,%function
	.code	32
on_b:                                   @ @on_b
.Lfunc_begin1:
	.fnstart
	.cfi_startproc
@ %bb.0:
	@DEBUG_VALUE: on_b:x <- $r0
	.loc	1 40 11 prologue_end is_stmt 1  @ src/main.c:40:11
	ldr	r1, .LCPI1_0
	cmp	r0, #1000
	movls	r1, #7
	add	r0, r1, r0
.Ltmp20:
	@DEBUG_VALUE: on_b:x <- $r0
	.loc	1 45 5                          @ src/main.c:45:5
	bx	lr
.Ltmp21:
	.loc	1 0 5 is_stmt 0                 @ :0:5
.Ltmp22:
	.p2align	2
@ %bb.1:
.LCPI1_0:
	.long	4294966296                      @ 0xfffffc18
.Lfunc_end1:
	.size	on_b, .Lfunc_end1-on_b
	.cfi_endproc
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_start                        @ -- Begin function on_start
	.p2align	2
	.type	on_start,%function
	.code	16
	.thumb_func
on_start:                               @ @on_start
.Lfunc_begin2:
	.fnstart
	.cfi_startproc
@ %bb.0:
	.loc	1 50 11 prologue_end is_stmt 1  @ src/main.c:50:11
	ldr	r0, .LCPI2_0
	movs	r1, #0
	str	r1, [r0]
	.loc	1 51 19                         @ src/main.c:51:19
	movs	r0, #5
	lsls	r0, r0, #24
	strh	r1, [r0]
	.loc	1 52 1                          @ src/main.c:52:1
	bx	lr
.Ltmp23:
	.loc	1 0 1 is_stmt 0                 @ :0:1
.Ltmp24:
	.p2align	2
@ %bb.1:
.LCPI2_0:
	.long	score
.Lfunc_end2:
	.size	on_start, .Lfunc_end2-on_start
	.cfi_endproc
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	on_direction                    @ -- Begin function on_direction
	.p2align	2
	.type	on_direction,%function
	.code	16
	.thumb_func
on_direction:                           @ @on_direction
.Lfunc_begin3:
	.loc	1 55 0 is_stmt 1                @ src/main.c:55:0
	.fnstart
	.cfi_startproc
@ %bb.0:
	@DEBUG_VALUE: on_direction:right <- $r0
	.save	{r4, lr}
	push	{r4, lr}
	.cfi_def_cfa_offset 8
	.cfi_offset lr, -4
	.cfi_offset r4, -8
.Ltmp25:
	.loc	1 56 30 prologue_end            @ src/main.c:56:30
	cmp	r0, #0
	beq	.LBB3_2
.Ltmp26:
@ %bb.1:
	@DEBUG_VALUE: on_direction:right <- $r0
	.loc	1 0 30 is_stmt 0                @ src/main.c:0:30
	ldr	r1, .LCPI3_1
	b	.LBB3_3
.Ltmp27:
.LBB3_2:
	@DEBUG_VALUE: on_direction:right <- $r0
	.loc	1 56 30                         @ src/main.c:56:30
	ldr	r1, .LCPI3_0
.Ltmp28:
.LBB3_3:
	@DEBUG_VALUE: on_direction:right <- $r0
	.loc	1 56 23 is_stmt 1               @ src/main.c:56:23
	ldr	r4, .LCPI3_2
	ldr	r0, [r4]
.Ltmp29:
	@DEBUG_VALUE: on_direction:right <- [DW_OP_LLVM_entry_value 1] $r0
	.loc	1 56 13 is_stmt 0               @ src/main.c:56:13
	bl	iwram_mix
.Ltmp30:
	.loc	1 56 11 is_stmt 1               @ src/main.c:56:11
	str	r0, [r4]
	.loc	1 57 1 epilogue_begin           @ src/main.c:57:1
	pop	{r4}
	pop	{r0}
	bx	r0
.Ltmp31:
	.loc	1 0 1 is_stmt 0                 @ :0:1
.Ltmp32:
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
	.cfi_endproc
	.cantunwind
	.fnend
                                        @ -- End function
	.globl	main                            @ -- Begin function main
	.p2align	2
	.type	main,%function
	.code	16
	.thumb_func
main:                                   @ @main
.Lfunc_begin4:
	.loc	1 59 0 is_stmt 1                @ src/main.c:59:0
	.fnstart
	.cfi_startproc
@ %bb.0:
	.pad	#8
	sub	sp, #8
	.cfi_def_cfa_offset 8
	ldr	r5, .LCPI4_0
.Ltmp33:
	.loc	1 60 17 prologue_end            @ src/main.c:60:17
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
.Ltmp34:
	.loc	1 69 32                         @ src/main.c:69:32
	ldr	r0, [r7]
	.loc	1 69 25 is_stmt 0               @ src/main.c:69:25
	lsls	r0, r0, #29
	lsrs	r0, r0, #28
	ldr	r1, .LCPI4_5
	ldrh	r0, [r1, r0]
	.loc	1 69 23                         @ src/main.c:69:23
	strh	r0, [r6]
.LBB4_2:                                @ =>This Loop Header: Depth=1
                                        @     Child Loop BB4_3 Depth 2
.Ltmp35:
	.loc	1 20 12 is_stmt 1               @ src/main.c:20:12 @[ src/main.c:62:9 ]
	ldrh	r0, [r5]
	.loc	1 20 5 is_stmt 0                @ src/main.c:20:5 @[ src/main.c:62:9 ]
	cmp	r0, #159
	bhi	.LBB4_2
.LBB4_3:                                @   Parent Loop BB4_2 Depth=1
                                        @ =>  This Inner Loop Header: Depth=2
	.loc	1 21 12 is_stmt 1               @ src/main.c:21:12 @[ src/main.c:62:9 ]
	ldrh	r0, [r5]
	.loc	1 21 5 is_stmt 0                @ src/main.c:21:5 @[ src/main.c:62:9 ]
	cmp	r0, #160
	blo	.LBB4_3
.Ltmp36:
@ %bb.4:                                @   in Loop: Header=BB4_2 Depth=1
	.loc	1 0 5                           @ src/main.c:0:5
	ldr	r1, .LCPI4_1
	.loc	1 63 9 is_stmt 1                @ src/main.c:63:9
	ldr	r0, [r1]
	adds	r0, r0, #1
	str	r0, [r1]
	.loc	1 64 26                         @ src/main.c:64:26
	ldr	r0, .LCPI4_2
	ldrh	r4, [r0]
	.loc	1 64 39 is_stmt 0               @ src/main.c:64:39
	ldr	r0, .LCPI4_3
	eors	r4, r0
.Ltmp37:
	@DEBUG_VALUE: keys <- $r4
	.loc	1 65 18 is_stmt 1               @ src/main.c:65:18
	lsls	r0, r4, #31
	beq	.LBB4_6
.Ltmp38:
@ %bb.5:                                @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 65 40                         @ src/main.c:65:40
	ldr	r0, [r7]
	.loc	1 65 35 is_stmt 0               @ src/main.c:65:35
	bl	on_a
.Ltmp39:
	.loc	1 65 33 is_stmt 1               @ src/main.c:65:33
	str	r0, [r7]
.Ltmp40:
.LBB4_6:                                @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 66 18                         @ src/main.c:66:18
	lsls	r0, r4, #30
	bpl	.LBB4_8
.Ltmp41:
@ %bb.7:                                @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 66 40                         @ src/main.c:66:40
	ldr	r0, [r7]
	.loc	1 66 35 is_stmt 0               @ src/main.c:66:35
	bl	on_b
.Ltmp42:
	.loc	1 66 33 is_stmt 1               @ src/main.c:66:33
	str	r0, [r7]
.Ltmp43:
.LBB4_8:                                @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 67 18                         @ src/main.c:67:18
	lsls	r0, r4, #28
	bpl	.LBB4_10
.Ltmp44:
@ %bb.9:                                @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 67 31                         @ src/main.c:67:31
	bl	on_start
.Ltmp45:
.LBB4_10:                               @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 68 18                         @ src/main.c:68:18
	lsls	r0, r4, #26
	lsrs	r0, r0, #30
	beq	.LBB4_1
.Ltmp46:
@ %bb.11:                               @   in Loop: Header=BB4_2 Depth=1
	@DEBUG_VALUE: keys <- $r4
	.loc	1 68 62                         @ src/main.c:68:62
	ldr	r0, [sp, #4]                    @ 4-byte Reload
	ands	r4, r0
.Ltmp47:
	.loc	1 68 44 is_stmt 0               @ src/main.c:68:44
	movs	r0, r4
	bl	on_direction
.Ltmp48:
	.loc	1 0 44                          @ src/main.c:0:44
	b	.LBB4_1
.Ltmp49:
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
	.cfi_endproc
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

	.section	.debug_loclists,"",%progbits
	.long	.Ldebug_list_header_end0-.Ldebug_list_header_start0 @ Length
.Ldebug_list_header_start0:
	.short	5                               @ Version
	.byte	4                               @ Address size
	.byte	0                               @ Segment selector size
	.long	3                               @ Offset entry count
.Lloclists_table_base0:
	.long	.Ldebug_loc0-.Lloclists_table_base0
	.long	.Ldebug_loc1-.Lloclists_table_base0
	.long	.Ldebug_loc2-.Lloclists_table_base0
.Ldebug_loc0:
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Lfunc_begin0-.Lfunc_begin0    @   starting offset
	.uleb128 .Ltmp0-.Lfunc_begin0           @   ending offset
	.byte	1                               @ Loc expr size
	.byte	80                              @ DW_OP_reg0
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp0-.Lfunc_begin0           @   starting offset
	.uleb128 .Ltmp1-.Lfunc_begin0           @   ending offset
	.byte	1                               @ Loc expr size
	.byte	81                              @ DW_OP_reg1
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp2-.Lfunc_begin0           @   starting offset
	.uleb128 .Ltmp7-.Lfunc_begin0           @   ending offset
	.byte	1                               @ Loc expr size
	.byte	81                              @ DW_OP_reg1
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp9-.Lfunc_begin0           @   starting offset
	.uleb128 .Ltmp10-.Lfunc_begin0          @   ending offset
	.byte	1                               @ Loc expr size
	.byte	81                              @ DW_OP_reg1
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp12-.Lfunc_begin0          @   starting offset
	.uleb128 .Ltmp18-.Lfunc_begin0          @   ending offset
	.byte	1                               @ Loc expr size
	.byte	81                              @ DW_OP_reg1
	.byte	0                               @ DW_LLE_end_of_list
.Ldebug_loc1:
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Lfunc_begin3-.Lfunc_begin0    @   starting offset
	.uleb128 .Ltmp29-.Lfunc_begin0          @   ending offset
	.byte	1                               @ Loc expr size
	.byte	80                              @ DW_OP_reg0
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp29-.Lfunc_begin0          @   starting offset
	.uleb128 .Ltmp31-.Lfunc_begin0          @   ending offset
	.byte	4                               @ Loc expr size
	.byte	163                             @ DW_OP_entry_value
	.byte	1                               @ 1
	.byte	80                              @ DW_OP_reg0
	.byte	159                             @ DW_OP_stack_value
	.byte	0                               @ DW_LLE_end_of_list
.Ldebug_loc2:
	.byte	4                               @ DW_LLE_offset_pair
	.uleb128 .Ltmp37-.Lfunc_begin0          @   starting offset
	.uleb128 .Ltmp47-.Lfunc_begin0          @   ending offset
	.byte	1                               @ Loc expr size
	.byte	84                              @ DW_OP_reg4
	.byte	0                               @ DW_LLE_end_of_list
.Ldebug_list_header_end0:
	.section	.debug_abbrev,"",%progbits
	.byte	1                               @ Abbreviation Code
	.byte	17                              @ DW_TAG_compile_unit
	.byte	1                               @ DW_CHILDREN_yes
	.byte	37                              @ DW_AT_producer
	.byte	37                              @ DW_FORM_strx1
	.byte	19                              @ DW_AT_language
	.byte	5                               @ DW_FORM_data2
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	114                             @ DW_AT_str_offsets_base
	.byte	23                              @ DW_FORM_sec_offset
	.byte	16                              @ DW_AT_stmt_list
	.byte	23                              @ DW_FORM_sec_offset
	.byte	27                              @ DW_AT_comp_dir
	.byte	37                              @ DW_FORM_strx1
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	115                             @ DW_AT_addr_base
	.byte	23                              @ DW_FORM_sec_offset
	.ascii	"\214\001"                      @ DW_AT_loclists_base
	.byte	23                              @ DW_FORM_sec_offset
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	2                               @ Abbreviation Code
	.byte	4                               @ DW_TAG_enumeration_type
	.byte	1                               @ DW_CHILDREN_yes
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	11                              @ DW_AT_byte_size
	.byte	11                              @ DW_FORM_data1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	3                               @ Abbreviation Code
	.byte	40                              @ DW_TAG_enumerator
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	28                              @ DW_AT_const_value
	.byte	15                              @ DW_FORM_udata
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	4                               @ Abbreviation Code
	.byte	36                              @ DW_TAG_base_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	62                              @ DW_AT_encoding
	.byte	11                              @ DW_FORM_data1
	.byte	11                              @ DW_AT_byte_size
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	5                               @ Abbreviation Code
	.byte	15                              @ DW_TAG_pointer_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	6                               @ Abbreviation Code
	.byte	53                              @ DW_TAG_volatile_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	7                               @ Abbreviation Code
	.byte	22                              @ DW_TAG_typedef
	.byte	0                               @ DW_CHILDREN_no
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	8                               @ Abbreviation Code
	.byte	46                              @ DW_TAG_subprogram
	.byte	1                               @ DW_CHILDREN_yes
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	64                              @ DW_AT_frame_base
	.byte	24                              @ DW_FORM_exprloc
	.byte	122                             @ DW_AT_call_all_calls
	.byte	25                              @ DW_FORM_flag_present
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	39                              @ DW_AT_prototyped
	.byte	25                              @ DW_FORM_flag_present
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	63                              @ DW_AT_external
	.byte	25                              @ DW_FORM_flag_present
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	9                               @ Abbreviation Code
	.byte	5                               @ DW_TAG_formal_parameter
	.byte	0                               @ DW_CHILDREN_no
	.byte	2                               @ DW_AT_location
	.byte	34                              @ DW_FORM_loclistx
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	10                              @ Abbreviation Code
	.byte	5                               @ DW_TAG_formal_parameter
	.byte	0                               @ DW_CHILDREN_no
	.byte	2                               @ DW_AT_location
	.byte	24                              @ DW_FORM_exprloc
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	11                              @ Abbreviation Code
	.byte	46                              @ DW_TAG_subprogram
	.byte	0                               @ DW_CHILDREN_no
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	64                              @ DW_AT_frame_base
	.byte	24                              @ DW_FORM_exprloc
	.byte	122                             @ DW_AT_call_all_calls
	.byte	25                              @ DW_FORM_flag_present
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	39                              @ DW_AT_prototyped
	.byte	25                              @ DW_FORM_flag_present
	.byte	63                              @ DW_AT_external
	.byte	25                              @ DW_FORM_flag_present
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	12                              @ Abbreviation Code
	.byte	46                              @ DW_TAG_subprogram
	.byte	1                               @ DW_CHILDREN_yes
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	64                              @ DW_AT_frame_base
	.byte	24                              @ DW_FORM_exprloc
	.byte	122                             @ DW_AT_call_all_calls
	.byte	25                              @ DW_FORM_flag_present
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	39                              @ DW_AT_prototyped
	.byte	25                              @ DW_FORM_flag_present
	.byte	63                              @ DW_AT_external
	.byte	25                              @ DW_FORM_flag_present
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	13                              @ Abbreviation Code
	.byte	46                              @ DW_TAG_subprogram
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	39                              @ DW_AT_prototyped
	.byte	25                              @ DW_FORM_flag_present
	.byte	32                              @ DW_AT_inline
	.byte	33                              @ DW_FORM_implicit_const
	.byte	1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	14                              @ Abbreviation Code
	.byte	11                              @ DW_TAG_lexical_block
	.byte	1                               @ DW_CHILDREN_yes
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	15                              @ Abbreviation Code
	.byte	52                              @ DW_TAG_variable
	.byte	0                               @ DW_CHILDREN_no
	.byte	2                               @ DW_AT_location
	.byte	34                              @ DW_FORM_loclistx
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	16                              @ Abbreviation Code
	.byte	29                              @ DW_TAG_inlined_subroutine
	.byte	0                               @ DW_CHILDREN_no
	.byte	49                              @ DW_AT_abstract_origin
	.byte	19                              @ DW_FORM_ref4
	.byte	17                              @ DW_AT_low_pc
	.byte	27                              @ DW_FORM_addrx
	.byte	18                              @ DW_AT_high_pc
	.byte	6                               @ DW_FORM_data4
	.byte	88                              @ DW_AT_call_file
	.byte	11                              @ DW_FORM_data1
	.byte	89                              @ DW_AT_call_line
	.byte	11                              @ DW_FORM_data1
	.byte	87                              @ DW_AT_call_column
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	17                              @ Abbreviation Code
	.byte	52                              @ DW_TAG_variable
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	63                              @ DW_AT_external
	.byte	25                              @ DW_FORM_flag_present
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	2                               @ DW_AT_location
	.byte	24                              @ DW_FORM_exprloc
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	18                              @ Abbreviation Code
	.byte	52                              @ DW_TAG_variable
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	58                              @ DW_AT_decl_file
	.byte	11                              @ DW_FORM_data1
	.byte	59                              @ DW_AT_decl_line
	.byte	11                              @ DW_FORM_data1
	.byte	2                               @ DW_AT_location
	.byte	24                              @ DW_FORM_exprloc
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	19                              @ Abbreviation Code
	.byte	1                               @ DW_TAG_array_type
	.byte	1                               @ DW_CHILDREN_yes
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	20                              @ Abbreviation Code
	.byte	33                              @ DW_TAG_subrange_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	55                              @ DW_AT_count
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	21                              @ Abbreviation Code
	.byte	38                              @ DW_TAG_const_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	73                              @ DW_AT_type
	.byte	19                              @ DW_FORM_ref4
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	22                              @ Abbreviation Code
	.byte	36                              @ DW_TAG_base_type
	.byte	0                               @ DW_CHILDREN_no
	.byte	3                               @ DW_AT_name
	.byte	37                              @ DW_FORM_strx1
	.byte	11                              @ DW_AT_byte_size
	.byte	11                              @ DW_FORM_data1
	.byte	62                              @ DW_AT_encoding
	.byte	11                              @ DW_FORM_data1
	.byte	0                               @ EOM(1)
	.byte	0                               @ EOM(2)
	.byte	0                               @ EOM(3)
	.section	.debug_info,"",%progbits
.Lcu_begin0:
	.long	.Ldebug_info_end0-.Ldebug_info_start0 @ Length of Unit
.Ldebug_info_start0:
	.short	5                               @ DWARF version number
	.byte	1                               @ DWARF Unit Type
	.byte	4                               @ Address Size (in bytes)
	.long	.debug_abbrev                   @ Offset Into Abbrev. Section
	.byte	1                               @ Abbrev [1] 0xc:0x11c DW_TAG_compile_unit
	.byte	0                               @ DW_AT_producer
	.short	29                              @ DW_AT_language
	.byte	1                               @ DW_AT_name
	.long	.Lstr_offsets_base0             @ DW_AT_str_offsets_base
	.long	.Lline_table_start0             @ DW_AT_stmt_list
	.byte	2                               @ DW_AT_comp_dir
	.byte	0                               @ DW_AT_low_pc
	.long	.Lfunc_end4-.Lfunc_begin0       @ DW_AT_high_pc
	.long	.Laddr_table_base0              @ DW_AT_addr_base
	.long	.Lloclists_table_base0          @ DW_AT_loclists_base
	.byte	2                               @ Abbrev [2] 0x27:0x1b DW_TAG_enumeration_type
	.long	66                              @ DW_AT_type
	.byte	4                               @ DW_AT_byte_size
	.byte	1                               @ DW_AT_decl_file
	.byte	11                              @ DW_AT_decl_line
	.byte	3                               @ Abbrev [3] 0x2f:0x3 DW_TAG_enumerator
	.byte	4                               @ DW_AT_name
	.byte	1                               @ DW_AT_const_value
	.byte	3                               @ Abbrev [3] 0x32:0x3 DW_TAG_enumerator
	.byte	5                               @ DW_AT_name
	.byte	2                               @ DW_AT_const_value
	.byte	3                               @ Abbrev [3] 0x35:0x3 DW_TAG_enumerator
	.byte	6                               @ DW_AT_name
	.byte	4                               @ DW_AT_const_value
	.byte	3                               @ Abbrev [3] 0x38:0x3 DW_TAG_enumerator
	.byte	7                               @ DW_AT_name
	.byte	8                               @ DW_AT_const_value
	.byte	3                               @ Abbrev [3] 0x3b:0x3 DW_TAG_enumerator
	.byte	8                               @ DW_AT_name
	.byte	16                              @ DW_AT_const_value
	.byte	3                               @ Abbrev [3] 0x3e:0x3 DW_TAG_enumerator
	.byte	9                               @ DW_AT_name
	.byte	32                              @ DW_AT_const_value
	.byte	0                               @ End Of Children Mark
	.byte	4                               @ Abbrev [4] 0x42:0x4 DW_TAG_base_type
	.byte	3                               @ DW_AT_name
	.byte	7                               @ DW_AT_encoding
	.byte	4                               @ DW_AT_byte_size
	.byte	5                               @ Abbrev [5] 0x46:0x5 DW_TAG_pointer_type
	.long	75                              @ DW_AT_type
	.byte	6                               @ Abbrev [6] 0x4b:0x5 DW_TAG_volatile_type
	.long	80                              @ DW_AT_type
	.byte	7                               @ Abbrev [7] 0x50:0x8 DW_TAG_typedef
	.long	88                              @ DW_AT_type
	.byte	11                              @ DW_AT_name
	.byte	2                               @ DW_AT_decl_file
	.byte	247                             @ DW_AT_decl_line
	.byte	4                               @ Abbrev [4] 0x58:0x4 DW_TAG_base_type
	.byte	10                              @ DW_AT_name
	.byte	7                               @ DW_AT_encoding
	.byte	2                               @ DW_AT_byte_size
	.byte	8                               @ Abbrev [8] 0x5c:0x19 DW_TAG_subprogram
	.byte	0                               @ DW_AT_low_pc
	.long	.Lfunc_end0-.Lfunc_begin0       @ DW_AT_high_pc
	.byte	1                               @ DW_AT_frame_base
	.byte	93
                                        @ DW_AT_call_all_calls
	.byte	18                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	25                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
	.long	240                             @ DW_AT_type
                                        @ DW_AT_external
	.byte	9                               @ Abbrev [9] 0x6b:0x9 DW_TAG_formal_parameter
	.byte	0                               @ DW_AT_location
	.byte	24                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	25                              @ DW_AT_decl_line
	.long	240                             @ DW_AT_type
	.byte	0                               @ End Of Children Mark
	.byte	8                               @ Abbrev [8] 0x75:0x1a DW_TAG_subprogram
	.byte	1                               @ DW_AT_low_pc
	.long	.Lfunc_end1-.Lfunc_begin1       @ DW_AT_high_pc
	.byte	1                               @ DW_AT_frame_base
	.byte	93
                                        @ DW_AT_call_all_calls
	.byte	19                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	39                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
	.long	240                             @ DW_AT_type
                                        @ DW_AT_external
	.byte	10                              @ Abbrev [10] 0x84:0xa DW_TAG_formal_parameter
	.byte	1                               @ DW_AT_location
	.byte	80
	.byte	24                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	39                              @ DW_AT_decl_line
	.long	240                             @ DW_AT_type
	.byte	0                               @ End Of Children Mark
	.byte	11                              @ Abbrev [11] 0x8f:0xb DW_TAG_subprogram
	.byte	2                               @ DW_AT_low_pc
	.long	.Lfunc_end2-.Lfunc_begin2       @ DW_AT_high_pc
	.byte	1                               @ DW_AT_frame_base
	.byte	93
                                        @ DW_AT_call_all_calls
	.byte	20                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	49                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
                                        @ DW_AT_external
	.byte	12                              @ Abbrev [12] 0x9a:0x15 DW_TAG_subprogram
	.byte	3                               @ DW_AT_low_pc
	.long	.Lfunc_end3-.Lfunc_begin3       @ DW_AT_high_pc
	.byte	1                               @ DW_AT_frame_base
	.byte	93
                                        @ DW_AT_call_all_calls
	.byte	21                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	55                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
                                        @ DW_AT_external
	.byte	9                               @ Abbrev [9] 0xa5:0x9 DW_TAG_formal_parameter
	.byte	1                               @ DW_AT_location
	.byte	25                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	55                              @ DW_AT_decl_line
	.long	291                             @ DW_AT_type
	.byte	0                               @ End Of Children Mark
	.byte	13                              @ Abbrev [13] 0xaf:0x4 DW_TAG_subprogram
	.byte	12                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	19                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
                                        @ DW_AT_inline
	.byte	8                               @ Abbrev [8] 0xb3:0x2d DW_TAG_subprogram
	.byte	4                               @ DW_AT_low_pc
	.long	.Lfunc_end4-.Lfunc_begin4       @ DW_AT_high_pc
	.byte	1                               @ DW_AT_frame_base
	.byte	93
                                        @ DW_AT_call_all_calls
	.byte	22                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	59                              @ DW_AT_decl_line
                                        @ DW_AT_prototyped
	.long	291                             @ DW_AT_type
                                        @ DW_AT_external
	.byte	14                              @ Abbrev [14] 0xc2:0x1d DW_TAG_lexical_block
	.byte	5                               @ DW_AT_low_pc
	.long	.Ltmp49-.Ltmp34                 @ DW_AT_high_pc
	.byte	15                              @ Abbrev [15] 0xc8:0x9 DW_TAG_variable
	.byte	2                               @ DW_AT_location
	.byte	26                              @ DW_AT_name
	.byte	1                               @ DW_AT_decl_file
	.byte	64                              @ DW_AT_decl_line
	.long	240                             @ DW_AT_type
	.byte	16                              @ Abbrev [16] 0xd1:0xd DW_TAG_inlined_subroutine
	.long	175                             @ DW_AT_abstract_origin
	.byte	6                               @ DW_AT_low_pc
	.long	.Ltmp36-.Ltmp35                 @ DW_AT_high_pc
	.byte	1                               @ DW_AT_call_file
	.byte	62                              @ DW_AT_call_line
	.byte	9                               @ DW_AT_call_column
	.byte	0                               @ End Of Children Mark
	.byte	0                               @ End Of Children Mark
	.byte	17                              @ Abbrev [17] 0xe0:0xb DW_TAG_variable
	.byte	13                              @ DW_AT_name
	.long	235                             @ DW_AT_type
                                        @ DW_AT_external
	.byte	1                               @ DW_AT_decl_file
	.byte	13                              @ DW_AT_decl_line
	.byte	2                               @ DW_AT_location
	.byte	161
	.byte	7
	.byte	6                               @ Abbrev [6] 0xeb:0x5 DW_TAG_volatile_type
	.long	240                             @ DW_AT_type
	.byte	7                               @ Abbrev [7] 0xf0:0x8 DW_TAG_typedef
	.long	66                              @ DW_AT_type
	.byte	14                              @ DW_AT_name
	.byte	2                               @ DW_AT_decl_file
	.byte	202                             @ DW_AT_decl_line
	.byte	17                              @ Abbrev [17] 0xf8:0xb DW_TAG_variable
	.byte	15                              @ DW_AT_name
	.long	235                             @ DW_AT_type
                                        @ DW_AT_external
	.byte	1                               @ DW_AT_decl_file
	.byte	14                              @ DW_AT_decl_line
	.byte	2                               @ DW_AT_location
	.byte	161
	.byte	8
	.byte	18                              @ Abbrev [18] 0x103:0xb DW_TAG_variable
	.byte	16                              @ DW_AT_name
	.long	270                             @ DW_AT_type
	.byte	1                               @ DW_AT_decl_file
	.byte	15                              @ DW_AT_decl_line
	.byte	2                               @ DW_AT_location
	.byte	161
	.byte	9
	.byte	19                              @ Abbrev [19] 0x10e:0xc DW_TAG_array_type
	.long	282                             @ DW_AT_type
	.byte	20                              @ Abbrev [20] 0x113:0x6 DW_TAG_subrange_type
	.long	287                             @ DW_AT_type
	.byte	8                               @ DW_AT_count
	.byte	0                               @ End Of Children Mark
	.byte	21                              @ Abbrev [21] 0x11a:0x5 DW_TAG_const_type
	.long	80                              @ DW_AT_type
	.byte	22                              @ Abbrev [22] 0x11f:0x4 DW_TAG_base_type
	.byte	17                              @ DW_AT_name
	.byte	8                               @ DW_AT_byte_size
	.byte	7                               @ DW_AT_encoding
	.byte	4                               @ Abbrev [4] 0x123:0x4 DW_TAG_base_type
	.byte	23                              @ DW_AT_name
	.byte	5                               @ DW_AT_encoding
	.byte	4                               @ DW_AT_byte_size
	.byte	0                               @ End Of Children Mark
.Ldebug_info_end0:
	.section	.debug_str_offsets,"",%progbits
	.long	112                             @ Length of String Offsets Set
	.short	5
	.short	0
.Lstr_offsets_base0:
	.section	.debug_str,"MS",%progbits,1
.Linfo_string0:
	.asciz	"Homebrew clang version 23.1.5" @ string offset=0 ; Homebrew clang version 23.1.5
.Linfo_string1:
	.asciz	"/Users/andrew/Source/decomp-dj/examples/gba-test/src/main.c" @ string offset=30 ; /Users/andrew/Source/decomp-dj/examples/gba-test/src/main.c
.Linfo_string2:
	.asciz	"/Users/andrew/Source/decomp-dj/examples/gba-test" @ string offset=90 ; /Users/andrew/Source/decomp-dj/examples/gba-test
.Linfo_string3:
	.asciz	"unsigned int"                  @ string offset=139 ; unsigned int
.Linfo_string4:
	.asciz	"KEY_A"                         @ string offset=152 ; KEY_A
.Linfo_string5:
	.asciz	"KEY_B"                         @ string offset=158 ; KEY_B
.Linfo_string6:
	.asciz	"KEY_SELECT"                    @ string offset=164 ; KEY_SELECT
.Linfo_string7:
	.asciz	"KEY_START"                     @ string offset=175 ; KEY_START
.Linfo_string8:
	.asciz	"KEY_RIGHT"                     @ string offset=185 ; KEY_RIGHT
.Linfo_string9:
	.asciz	"KEY_LEFT"                      @ string offset=195 ; KEY_LEFT
.Linfo_string10:
	.asciz	"unsigned short"                @ string offset=204 ; unsigned short
.Linfo_string11:
	.asciz	"uint16_t"                      @ string offset=219 ; uint16_t
.Linfo_string12:
	.asciz	"wait_vblank"                   @ string offset=228 ; wait_vblank
.Linfo_string13:
	.asciz	"score"                         @ string offset=240 ; score
.Linfo_string14:
	.asciz	"uint32_t"                      @ string offset=246 ; uint32_t
.Linfo_string15:
	.asciz	"frames"                        @ string offset=255 ; frames
.Linfo_string16:
	.asciz	"colors"                        @ string offset=262 ; colors
.Linfo_string17:
	.asciz	"__ARRAY_SIZE_TYPE__"           @ string offset=269 ; __ARRAY_SIZE_TYPE__
.Linfo_string18:
	.asciz	"on_a"                          @ string offset=289 ; on_a
.Linfo_string19:
	.asciz	"on_b"                          @ string offset=294 ; on_b
.Linfo_string20:
	.asciz	"on_start"                      @ string offset=299 ; on_start
.Linfo_string21:
	.asciz	"on_direction"                  @ string offset=308 ; on_direction
.Linfo_string22:
	.asciz	"main"                          @ string offset=321 ; main
.Linfo_string23:
	.asciz	"int"                           @ string offset=326 ; int
.Linfo_string24:
	.asciz	"x"                             @ string offset=330 ; x
.Linfo_string25:
	.asciz	"right"                         @ string offset=332 ; right
.Linfo_string26:
	.asciz	"keys"                          @ string offset=338 ; keys
	.section	.debug_str_offsets,"",%progbits
	.long	.Linfo_string0
	.long	.Linfo_string1
	.long	.Linfo_string2
	.long	.Linfo_string3
	.long	.Linfo_string4
	.long	.Linfo_string5
	.long	.Linfo_string6
	.long	.Linfo_string7
	.long	.Linfo_string8
	.long	.Linfo_string9
	.long	.Linfo_string10
	.long	.Linfo_string11
	.long	.Linfo_string12
	.long	.Linfo_string13
	.long	.Linfo_string14
	.long	.Linfo_string15
	.long	.Linfo_string16
	.long	.Linfo_string17
	.long	.Linfo_string18
	.long	.Linfo_string19
	.long	.Linfo_string20
	.long	.Linfo_string21
	.long	.Linfo_string22
	.long	.Linfo_string23
	.long	.Linfo_string24
	.long	.Linfo_string25
	.long	.Linfo_string26
	.section	.debug_addr,"",%progbits
	.long	.Ldebug_addr_end0-.Ldebug_addr_start0 @ Length of contribution
.Ldebug_addr_start0:
	.short	5                               @ DWARF version number
	.byte	4                               @ Address size
	.byte	0                               @ Segment selector size
.Laddr_table_base0:
	.long	.Lfunc_begin0
	.long	.Lfunc_begin1
	.long	.Lfunc_begin2
	.long	.Lfunc_begin3
	.long	.Lfunc_begin4
	.long	.Ltmp34
	.long	.Ltmp35
	.long	score
	.long	frames
	.long	colors
.Ldebug_addr_end0:
	.section	".note.GNU-stack","",%progbits
	.addrsig
	.addrsig_sym score
	.addrsig_sym frames
	.eabi_attribute	30, 1	@ Tag_ABI_optimization_goals
	.section	.debug_line,"",%progbits
.Lline_table_start0:
