/* tslint:disable */
/* eslint-disable */

/**
 * Run benchmarks. Each record is passed to `on_record(jsonl_line)`, each progress / N/A line
 * to `on_log(line)`. Returns the JSONL text of all records. Empty filter strings = all.
 */
export function bench(backend_name: string, categories: string, algs: string, ops: string, time_ms: number, samples: number, warmup_ms: number, target: string, runtime: string, emulated: boolean, on_record: Function, on_log: Function): string;

/**
 * `cpt info`-like output.
 */
export function info(): string;

/**
 * `cpt list` output (markdown).
 */
export function list(): string;

/**
 * Run vectors. `vectors` is a JSON object `{ "kem": "<kem.json text>", ... }`.
 * Returns the same text `cpt verify` prints; the last line is `RESULT pass=.. fail=.. skip=..`.
 */
export function verify(backend_name: string, vectors: string, verbose: boolean): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly bench: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number, p: number, q: any, r: any) => [number, number, number, number];
    readonly info: () => [number, number];
    readonly list: () => [number, number];
    readonly verify: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
