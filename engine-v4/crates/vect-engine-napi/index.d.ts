// Hand-written types for the promise-based methods of the v4 engine, and for loadGraph and loadGround. The other
// methods are not listed yet.
//
// Fields of package files that the format does not list are accepted and named in `unknownFields`, sorted, as
// `<file>: <path>` (array positions left out, `edges[].note`). Past 50 names one last entry reads "and N more".
//
// A rejected promise carries `err.code`: a variant name of the Rust EngineError (UnknownFormat, InvalidFile,
// SpaceNotFound, PackageChanged, ...), or InvalidArg, InvalidPath, Serialize or Panic from this shell.
// An argument of the wrong type (a number where a string is expected, a plain array for a Float32Array) throws at
// once, not as a rejected promise, with a code of napi, not of EngineError (`StringExpected` for that number,
// `InvalidArg` for that array). A BigInt inside `space` (addSpace) or `fingerprint` (searchSpace) throws at once the
// same way, with napi's `GenericFailure`.
// loadGraph and loadGround are synchronous and throw with the same `err.code` values as the promises reject with.
// The other synchronous methods (kbInfo, lookup, analyze, infer, loadLexicon, ...) throw with `GenericFailure`.
// Integers in results are numbers; beyond Number.MAX_SAFE_INTEGER they are BigInt.
// Await each call before the next: calls run on worker threads and are not ordered among themselves.

export interface SpaceInfo {
  space: string;
  model: { id: string; hfId?: string; revision: string };
  dimensions: number;
  /** Empty string when the file does not say */
  runDtype: string;
  storageDtype: string;
  /** Empty string when the file does not say */
  pooling: string;
  normalize: boolean;
  metric: string;
  roles: { query: string; passage: string };
  textTemplate: { id: string; version: string; cleaningRuleVersion?: string };
  /** Rows */
  count: number;
  /** Unknown fields of this file; filled by `spaces` */
  unknownFields: string[];
}

/** How the query vectors were made. `dtype` is recorded and never refuses; the other fields must match. */
export interface Fingerprint {
  revision: string;
  pooling: string;
  normalize: boolean;
  metric: string;
  /** The text put before the query (`roles.query` of the space) */
  prefix: string;
  dim: number;
  dtype: string;
}

export interface SpaceHits {
  /** Raw cosine similarity, highest first, ties by row order */
  hits: { ref: string; sim: number }[];
  /** Same order as the asked refs; null for an unknown ref */
  refs: (number | null)[];
  /** Over all rows of the space, for this query */
  mean: number;
  sd: number;
  count: number;
}

export class Engine {
  constructor();
  /**
   * Opens a v4 package folder (manifest.json) and drops everything loaded before, added spaces included.
   * Resolves to { manifest, present, unknownFields }. Of overlapping calls the one made last wins: an earlier one
   * that finishes after it rejects with PackageChanged. The folder is remembered by its resolved path; spaces,
   * loadVectors, loadGraph, loadGround and checkGround refuse another one with FolderMismatch.
   */
  openPackage(dir: string): Promise<{ manifest: Record<string, unknown>; present: string[]; unknownFields: string[] }>;
  /** Reads graph.json. Synchronous. */
  loadGraph(dir: string): { rows: number; unknownFields: string[] };
  /** Indexes the lines of ground.jsonl; `available` is false without the file. Synchronous. */
  loadGround(dir: string): { available: boolean };
  /**
   * Reads all of ground.jsonl and names its unknown fields; `lines` is 0 without the file. Needs openPackage.
   * For tools and tests: it parses every line, so it takes seconds on a large file.
   */
  checkGround(dir: string): Promise<{ lines: number; unknownFields: string[] }>;
  /** The `*.vec.json` files directly in `dir`, sorted by file name. Needs openPackage. */
  spaces(dir: string): Promise<SpaceInfo[]>;
  /**
   * Loads one space (replacing it) and resolves to its row count. Needs openPackage. Searches go on while the
   * file is read. Rejects with PackageChanged when openPackage ran in between (the same for addSpace).
   */
  loadVectors(dir: string, spaceId: string): Promise<number>;
  /**
   * The same space from memory: `data` is rows * dimensions unit vectors in the order of `refs`.
   * Does not need openPackage. `space.count` is ignored.
   */
  addSpace(space: Omit<SpaceInfo, "count" | "unknownFields">, refs: string[], data: Float32Array): Promise<number>;
  /** Exact scan of one space; one result per query vector (1 to 4). `topK` 0 gives only refs and statistics. */
  searchSpace(
    spaceId: string,
    query: { fingerprint: Fingerprint; vectors: Float32Array[] },
    opts: { topK: number; refs?: string[] },
  ): Promise<SpaceHits[]>;
  /**
   * Replaces rows of a space by weighted sums of its rows, each scaled to length 1: the row of refs[i] becomes the
   * sum of weight[k] x row(refs[to[k]]) for k from start[i] to start[i + 1] - 1. All sums read the rows as they were
   * before the call. Resolves to the number of rows that were replaced. Searches go on meanwhile and see either all
   * old or all new rows.
   * A ref without a row is not made; as an entry its weight goes to the row that is being made. A row that is not in
   * `refs` or has no entries stays; a sum of length 0 keeps the old row.
   * Rejects, changing nothing, with InvalidArg (`start` is not refs + 1 values from 0 up to the length of `to`, `to`
   * and `weight` differ in length, an index outside `refs`, a negative or non-finite weight, a ref twice),
   * SpaceNotFound, or PackageChanged (the package was reopened or the space replaced during the call).
   */
  mixRows(spaceId: string, refs: string[], mix: { start: Uint32Array; to: Uint32Array; weight: Float32Array }): Promise<number>;
  /** Unit vectors of single rows; null for an unknown ref */
  rowVectors(spaceId: string, refs: string[]): Promise<(Float32Array | null)[]>;
}
