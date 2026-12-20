export interface Call { contract: string; function: string; args: string[]; source: string; status: "broken" | "lost" | "opened" | "changed" | "same" | "fixed" | "inconclusive"; before: string; after: string; why: string | null }
/** `exit` is 0 when no break was found, 1 when something breaks, 2 when nothing could be concluded. It never means safe. */
export interface Result { exit: 0 | 1 | 2; text: string }
export interface CheckResult extends Result { report: { findings: Call[]; summary: { verdict: string; failed: boolean; not_covered: string[] }; [key: string]: unknown }; html: string }
export interface PlanResult extends Result { plan: { findings: Call[]; summary: { verdict: string; failed: boolean }; [key: string]: unknown } }
interface Common { network?: "mainnet" | "testnet"; rpc?: string; onCall?: (call: Call, n: number, total: number) => void }
export function check(o: Common & { id: string; code: Uint8Array | ArrayBuffer | string; state?: string; baseline?: string; call?: string[]; keep?: string[]; dependent?: string[]; assume?: Record<string, string>; afterUpgrade?: string[]; replay?: number }): Promise<CheckResult>;
export function last(o: Common & { id: string; keep?: string[]; replay?: number }): Promise<CheckResult>;
export function plan(o: Common & { steps: { id: string; code: Uint8Array | ArrayBuffer | string; old?: string }[]; state?: string; dependent?: string[]; replay?: number; atomic?: boolean }): Promise<PlanResult>;
export interface Changed { contract: string; old: string; new: string; at: string; findings: Call[]; still: number; gap: string | null }
export interface Waiting { contract: string; gate: string; number: number; ready_at: number; approvals: number; needed: number; findings: Call[]; gap: string | null }
export interface WatchResult extends Result { watch: { verdict: string; dependencies: { contract: string; reached_by: string[]; fixed: boolean }[]; changed: Changed[]; waiting: Waiting[]; [key: string]: unknown } }
export function watch(o: { id: string; network?: "mainnet" | "testnet"; rpc?: string; state?: string; call?: string[]; assume?: Record<string, string>; changed?: string[]; replay?: number }): Promise<WatchResult>;
export function proposal(o: Common & { gate: string; number: number }): Promise<PlanResult & { dry: string | null }>;
