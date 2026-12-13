import { useState } from 'react';
import type { CredentialSummary, NodeDescriptor, NodeExecutionRow, NodeSpec } from './types';

interface NodeConfigPanelProps {
    node: NodeSpec;
    descriptor?: NodeDescriptor;
    credentials: CredentialSummary[];
    nodeExecution?: NodeExecutionRow;
    canUpdate: boolean;
    onChange: (updated: NodeSpec) => void;
    onDelete: (nodeId: string) => void;
}

function asString(value: unknown, fallback = ''): string {
    return typeof value === 'string' ? value : fallback;
}

export default function NodeConfigPanel({
    node,
    descriptor,
    credentials,
    nodeExecution,
    canUpdate,
    onChange,
    onDelete,
}: NodeConfigPanelProps) {
    const [configText, setConfigText] = useState(JSON.stringify(node.config, null, 2));
    const [jsonError, setJsonError] = useState<string | null>(null);

    function updateField(key: string, value: unknown) {
        const nextConfig = { ...node.config, [key]: value };
        setConfigText(JSON.stringify(nextConfig, null, 2));
        setJsonError(null);
        onChange({ ...node, config: nextConfig });
    }

    function updateRawConfig(raw: string) {
        setConfigText(raw);
        try {
            const parsed: unknown = JSON.parse(raw);
            if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
                setJsonError(null);
                onChange({ ...node, config: parsed as Record<string, unknown> });
            } else {
                setJsonError('Config must be a JSON object.');
            }
        } catch {
            setJsonError('Invalid JSON syntax.');
        }
    }

    return (
        <div className="space-y-4 text-xs">
            <div className="flex items-center justify-between gap-2">
                <div>
                    <h3 className="text-sm font-semibold">{descriptor?.name ?? node.type}</h3>
                    <p className="font-mono text-[11px] text-zinc-400">
                        {node.id} · v{node.version}
                    </p>
                </div>
                {canUpdate && (
                    <button
                        type="button"
                        onClick={() => onDelete(node.id)}
                        className="rounded border border-red-500/40 px-2 py-1 text-[11px] text-red-400 hover:bg-red-500/10"
                    >
                        Remove
                    </button>
                )}
            </div>

            {descriptor?.description && <p className="text-zinc-400">{descriptor.description}</p>}

            <div>
                <label htmlFor="node-label" className="block font-medium text-zinc-300">
                    Display Label
                </label>
                <input
                    id="node-label"
                    type="text"
                    disabled={!canUpdate}
                    value={node.label ?? ''}
                    onChange={(e) => onChange({ ...node, label: e.target.value })}
                    className="mt-1 w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs"
                />
            </div>

            {node.type === 'network.http_request' && (
                <div className="space-y-3 rounded border border-zinc-800 bg-zinc-950/60 p-3">
                    <div>
                        <label htmlFor="http-method" className="block font-medium text-zinc-300">
                            HTTP Method
                        </label>
                        <select
                            id="http-method"
                            disabled={!canUpdate}
                            value={asString(node.config.method, 'GET')}
                            onChange={(e) => updateField('method', e.target.value)}
                            className="mt-1 w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1"
                        >
                            {['GET', 'POST', 'PUT', 'PATCH', 'DELETE'].map((m) => (
                                <option key={m} value={m}>
                                    {m}
                                </option>
                            ))}
                        </select>
                    </div>
                    <div>
                        <label htmlFor="http-url" className="block font-medium text-zinc-300">
                            URL (SSRF Protected)
                        </label>
                        <input
                            id="http-url"
                            type="text"
                            disabled={!canUpdate}
                            placeholder="https://api.example.com/v1/resource"
                            value={asString(node.config.url)}
                            onChange={(e) => updateField('url', e.target.value)}
                            className="mt-1 w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1 font-mono"
                        />
                    </div>
                    <div>
                        <label htmlFor="node-credential" className="block font-medium text-zinc-300">
                            Vault Credential
                        </label>
                        <select
                            id="node-credential"
                            disabled={!canUpdate}
                            value={node.credential_id ?? ''}
                            onChange={(e) =>
                                onChange({
                                    ...node,
                                    credential_id: e.target.value ? Number(e.target.value) : null,
                                })
                            }
                            className="mt-1 w-full rounded border border-zinc-700 bg-zinc-900 px-2 py-1"
                        >
                            <option value="">None</option>
                            {credentials.map((cred) => (
                                <option key={cred.id} value={cred.id}>
                                    {cred.name} ({cred.credential_type} v{cred.current_version})
                                </option>
                            ))}
                        </select>
                    </div>
                </div>
            )}

            {node.type === 'logic.if' && (
                <div>
                    <label htmlFor="if-condition" className="block font-medium text-zinc-300">
                        Condition Expression
                    </label>
                    <input
                        id="if-condition"
                        type="text"
                        disabled={!canUpdate}
                        placeholder="input.amount >= 100"
                        value={asString(node.config.condition)}
                        onChange={(e) => updateField('condition', e.target.value)}
                        className="mt-1 w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono"
                    />
                    <p className="mt-1 text-[11px] text-zinc-500">
                        Routes matching runs to <span className="text-emerald-400">true</span> and others to{' '}
                        <span className="text-amber-400">false</span>.
                    </p>
                </div>
            )}

            <div className="grid grid-cols-2 gap-2">
                <div>
                    <label htmlFor="node-retries" className="block font-medium text-zinc-300">
                        Max Attempts
                    </label>
                    <input
                        id="node-retries"
                        type="number"
                        min={1}
                        max={10}
                        disabled={!canUpdate}
                        value={node.retry?.max_attempts ?? descriptor?.default_retry.max_attempts ?? 1}
                        onChange={(e) =>
                            onChange({
                                ...node,
                                retry: {
                                    max_attempts: Math.max(1, Math.min(10, Number(e.target.value) || 1)),
                                    backoff_seconds: node.retry?.backoff_seconds ?? [5, 15],
                                },
                            })
                        }
                        className="mt-1 w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono"
                    />
                </div>
                <div>
                    <label htmlFor="node-timeout" className="block font-medium text-zinc-300">
                        Timeout (s)
                    </label>
                    <input
                        id="node-timeout"
                        type="number"
                        min={1}
                        max={300}
                        disabled={!canUpdate}
                        value={node.timeout_seconds ?? descriptor?.default_timeout_seconds ?? 15}
                        onChange={(e) =>
                            onChange({
                                ...node,
                                timeout_seconds: Math.max(1, Math.min(300, Number(e.target.value) || 15)),
                            })
                        }
                        className="mt-1 w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono"
                    />
                </div>
            </div>

            <div>
                <div className="flex items-center justify-between">
                    <label htmlFor="node-config-json" className="font-medium text-zinc-300">
                        Node Configuration JSON
                    </label>
                    <span className="font-mono text-[10px] text-zinc-500">{'{{ input.* }} / {{ nodes.* }}'}</span>
                </div>
                <textarea
                    id="node-config-json"
                    rows={7}
                    disabled={!canUpdate}
                    value={configText}
                    onChange={(e) => updateRawConfig(e.target.value)}
                    className="mt-1 w-full rounded border border-zinc-700 bg-zinc-950 p-2 font-mono text-[11px] text-emerald-300"
                />
                {jsonError && <p className="mt-1 text-red-400">{jsonError}</p>}
            </div>

            {nodeExecution && (
                <div className="space-y-2 rounded border border-zinc-800 bg-zinc-950 p-3">
                    <div className="flex items-center justify-between">
                        <span className="font-semibold text-zinc-200">Last Execution Inspector</span>
                        <span className="font-mono text-emerald-400">
                            {nodeExecution.status} ({nodeExecution.attempts}x)
                        </span>
                    </div>
                    {nodeExecution.error_message && <p className="text-red-400">{nodeExecution.error_message}</p>}
                    {nodeExecution.input_json && (
                        <div>
                            <p className="text-[10px] uppercase text-zinc-500">Input</p>
                            <pre className="mt-1 max-h-28 overflow-auto rounded bg-zinc-900 p-1.5 font-mono text-[10px]">
                                {nodeExecution.input_json}
                            </pre>
                        </div>
                    )}
                    {nodeExecution.output_json && (
                        <div>
                            <p className="text-[10px] uppercase text-zinc-500">Output</p>
                            <pre className="mt-1 max-h-28 overflow-auto rounded bg-zinc-900 p-1.5 font-mono text-[10px] text-emerald-300">
                                {nodeExecution.output_json}
                            </pre>
                        </div>
                    )}
                </div>
            )}
        </div>
    );
}
