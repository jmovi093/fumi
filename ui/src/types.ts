// Espejo de los tipos que serializa el servidor (fumi-lang y fumi-core).

export interface Entry {
  key: string;
  value: string;
  enabled: boolean;
  annotations?: string[];
}

export interface Common {
  headers: Entry[];
  auth_mode: string;
  auth: Record<string, Entry[]>;
  vars_pre: Entry[];
  vars_post: Entry[];
  script_pre: string;
  script_post: string;
  tests: string;
  docs: string;
}

export interface Body {
  json: string;
  text: string;
  xml: string;
  graphql: string;
  graphql_vars: string;
  form_urlencoded: Entry[];
  multipart: Entry[];
}

export interface RequestDoc extends Common {
  name: string;
  kind: string;
  seq: number | null;
  method: string;
  url: string;
  body_mode: string;
  query: Entry[];
  path_params: Entry[];
  body: Body;
  assertions: Entry[];
}

export interface Settings extends Common {
  name: string;
  seq: number | null;
}

export interface TreeNode {
  id: string;
  name: string;
  kind: 'folder' | 'request';
  seq: number | null;
  method?: string;
  children?: TreeNode[];
}

export interface CollectionInfo {
  path: string;
  name: string;
}

export interface Workspace {
  root: string;
  collections: CollectionInfo[];
  version: string;
}

export interface UpdateInfo {
  current: string;
  latest?: string;
  available: boolean;
  url?: string;
  notes?: string;
  error?: string;
}

export interface Tree {
  name: string;
  tree: TreeNode[];
  environments: string[];
}

export interface EnvView {
  vars: Entry[];
  secrets: Entry[];
  secret_values: Record<string, string>;
  overrides: Record<string, unknown>;
}

export interface VarInfo {
  value: unknown;
  source: string;
}
export type VarMap = Record<string, VarInfo>;

export interface Check {
  name: string;
  passed: boolean;
  error?: string;
}

export interface RunResponse {
  status: number;
  status_text: string;
  headers: [string, string][];
  url: string;
  wait_ms: number;
  total_ms: number;
  size: number;
}

export interface RunResult {
  id: string;
  name: string;
  request: { method: string; url: string; headers: [string, string][]; body: string | null } | null;
  response: RunResponse | null;
  error: string | null;
  script_errors: string[];
  tests: Check[];
  assertions: Check[];
  logs: { level: string; text: string }[];
  missing: string[];
  skipped: boolean;
  passed: boolean;
  body: string | null;
  body_base64: boolean;
  truncated: boolean;
  iteration?: number;
}

export interface HistoryMeta {
  at: number;
  environment: string;
  method: string;
  url: string;
  status: number;
  total_ms: number;
  size: number;
}

export interface HistoryEntry extends HistoryMeta {
  request_headers: [string, string][];
  status_text: string;
  headers: [string, string][];
  body: string | null;
  truncated: boolean;
}

export type DataRow = Record<string, string | number | boolean | null>;
