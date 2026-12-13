export interface PortDescriptor {
    name: string;
    label: string;
}

export interface RetryPolicy {
    max_attempts: number;
    backoff_seconds: number[];
}

export interface NodeDescriptor {
    id: string;
    name: string;
    category: string;
    description: string;
    version: number;
    input_ports: PortDescriptor[];
    output_ports: PortDescriptor[];
    config_schema: Record<string, unknown>;
    side_effect: string;
    default_retry: RetryPolicy;
    default_timeout_seconds: number;
}

export interface NodeSpec {
    id: string;
    type: string;
    version: number;
    label?: string | null;
    config: Record<string, unknown>;
    credential_id?: number | null;
    retry?: RetryPolicy | null;
    timeout_seconds?: number | null;
    position?: { x: number; y: number } | null;
}

export interface EdgeSpec {
    source: string;
    source_port: string;
    target: string;
    target_port: string;
}

export interface WorkflowDefinition {
    schema_version: number;
    nodes: NodeSpec[];
    edges: EdgeSpec[];
    policies?: {
        max_execution_seconds?: number;
    };
}

export interface ValidationIssue {
    code: string;
    path: string;
    message: string;
}

export interface CredentialSummary {
    id: number;
    name: string;
    credential_type: string;
    current_version: number;
}

export interface NodeExecutionRow {
    id: number;
    node_id: string;
    node_type: string;
    step_key: string;
    status: string;
    attempts: number;
    output_port: string | null;
    input_json: string | null;
    output_json: string | null;
    error_message: string | null;
}

export interface ExecutionSummary {
    id: number;
    status: string;
    trigger_kind: string;
    created_at: string;
    output_json?: string | null;
    error_message?: string | null;
}
