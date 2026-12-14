import '@xyflow/react/dist/style.css';
import {
    addEdge,
    Background,
    type Connection,
    Controls,
    type Edge,
    MiniMap,
    type Node,
    ReactFlow,
    useEdgesState,
    useNodesState,
} from '@xyflow/react';
import { Link, router } from '@inertiajs/react';
import { type FormEvent, useCallback, useMemo, useState } from 'react';
import { postJson } from '@/lib/csrf';
import AutomationNodeCard from './AutomationNodeCard';
import { autoLayoutDefinition, definitionToFlow, flowToDefinition, type StudioNodeData } from './graphMapper';
import NodeConfigPanel from './NodeConfigPanel';
import type {
    CredentialSummary,
    ExecutionSummary,
    NodeDescriptor,
    NodeExecutionRow,
    NodeSpec,
    ValidationIssue,
    WorkflowDefinition,
} from './types';

export interface StudioWebhookRecord {
    id: number;
    path_token: string;
    environment: string;
    require_signature: boolean;
    response_mode: string;
    is_active: boolean;
}

export interface StudioScheduleRecord {
    id: number;
    cron_expression: string;
    timezone: string;
    overlap_policy: string;
    is_active: boolean;
    next_run_at: string;
}

export interface StudioDomainEventRecord {
    id: number;
    event_name: string;
    is_active: boolean;
}

interface WorkflowStudioProps {
    workflowId: number;
    initialName: string;
    initialDescription: string;
    initialStatus: string;
    initialDefinition: WorkflowDefinition;
    publishedVersionId: number | null;
    versions: { id: number; version_number: number; definition_sha256: string; created_at: string }[];
    executions: ExecutionSummary[];
    latestNodeExecutions: NodeExecutionRow[];
    credentials: CredentialSummary[];
    nodeCatalog: NodeDescriptor[];
    webhooks?: StudioWebhookRecord[];
    schedules?: StudioScheduleRecord[];
    domainEvents?: StudioDomainEventRecord[];
    canUpdate: boolean;
    canPublish: boolean;
    canExecute: boolean;
    serverValidationError?: string;
}

type RightTab = 'run' | 'node' | 'triggers';

const NODE_TYPES = { automationNode: AutomationNodeCard };

function defaultConfigFor(descriptor: NodeDescriptor): Record<string, unknown> {
    switch (descriptor.id) {
        case 'data.set_fields':
            return { keep_existing: true, fields: { processed: true } };
        case 'data.json_transform':
            return { template: { data: '{{ input }}' } };
        case 'logic.if':
            return { condition: 'true' };
        case 'network.http_request':
            return { method: 'GET', url: 'https://api.example.com/health' };
        default:
            return {};
    }
}

export default function WorkflowStudio({
    workflowId,
    initialName,
    initialDescription,
    initialStatus,
    initialDefinition,
    publishedVersionId,
    versions,
    executions,
    latestNodeExecutions,
    credentials,
    nodeCatalog,
    webhooks = [],
    schedules = [],
    domainEvents = [],
    canUpdate,
    canPublish,
    canExecute,
    serverValidationError,
}: WorkflowStudioProps) {
    const initialFlow = useMemo(
        () => definitionToFlow(initialDefinition, nodeCatalog, latestNodeExecutions),
        [initialDefinition, nodeCatalog, latestNodeExecutions],
    );

    const [name, setName] = useState(initialName);
    const [nodes, setNodes, onNodesChange] = useNodesState<Node<StudioNodeData>>(initialFlow.nodes);
    const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>(initialFlow.edges);
    const [history, setHistory] = useState<WorkflowDefinition[]>([initialDefinition]);
    const [historyIndex, setHistoryIndex] = useState(0);

    const [showCatalog, setShowCatalog] = useState(true);
    const [showInspector, setShowInspector] = useState(true);
    const [rightTab, setRightTab] = useState<RightTab>('run');

    const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
    const [catalogSearch, setCatalogSearch] = useState('');
    const [categoryFilter, setCategoryFilter] = useState<string>('all');
    const [showRawJson, setShowRawJson] = useState(false);
    const [rawJsonDraft, setRawJsonDraft] = useState(() => JSON.stringify(initialDefinition, null, 2));
    const [execInput, setExecInput] = useState('{}');
    const [validationState, setValidationState] = useState<{
        checked: boolean;
        valid: boolean;
        issues: ValidationIssue[];
    }>({ checked: false, valid: true, issues: [] });

    // Triggers state
    const [createdWebhook, setCreatedWebhook] = useState<{
        webhook_path: string;
        signing_secret: string;
    } | null>(null);
    const [cronExpr, setCronExpr] = useState('*/15 * * * *');
    const [timezone, setTimezone] = useState('UTC');
    const [eventName, setEventName] = useState('');
    const [triggerMsg, setTriggerMsg] = useState<string | null>(null);
    const [triggerErr, setTriggerErr] = useState<string | null>(null);

    const currentDefinition = useCallback(
        () => flowToDefinition(initialDefinition, nodes, edges),
        [initialDefinition, nodes, edges],
    );

    const pushHistory = useCallback(
        (nextDef: WorkflowDefinition) => {
            setHistory((prev) => [...prev.slice(0, historyIndex + 1), nextDef]);
            setHistoryIndex((idx) => idx + 1);
            setRawJsonDraft(JSON.stringify(nextDef, null, 2));
        },
        [historyIndex],
    );

    const applyDefinition = useCallback(
        (nextDef: WorkflowDefinition, recordHistory = true) => {
            const mapped = definitionToFlow(nextDef, nodeCatalog, latestNodeExecutions);
            setNodes(mapped.nodes);
            setEdges(mapped.edges);
            if (recordHistory) {
                pushHistory(nextDef);
            } else {
                setRawJsonDraft(JSON.stringify(nextDef, null, 2));
            }
        },
        [nodeCatalog, latestNodeExecutions, setNodes, setEdges, pushHistory],
    );

    const onConnect = useCallback(
        (connection: Connection) => {
            if (!canUpdate) return;
            setEdges((existing) => {
                const updated = addEdge(
                    {
                        ...connection,
                        id: `${connection.source}:${connection.sourceHandle ?? 'output'}->${connection.target}:${connection.targetHandle ?? 'input'}`,
                        animated: true,
                    },
                    existing,
                );
                const nextDef = flowToDefinition(initialDefinition, nodes, updated);
                pushHistory(nextDef);
                return updated;
            });
        },
        [canUpdate, setEdges, initialDefinition, nodes, pushHistory],
    );

    function addNodeFromCatalog(descriptor: NodeDescriptor) {
        if (!canUpdate) return;
        const prefix = descriptor.id.replace(/[^a-z0-9]+/gi, '_');
        let idx = nodes.length + 1;
        while (nodes.some((n) => n.id === `${prefix}_${idx}`)) {
            idx += 1;
        }
        const id = `${prefix}_${idx}`;
        const newSpec: NodeSpec = {
            id,
            type: descriptor.id,
            version: descriptor.version,
            label: descriptor.name,
            config: defaultConfigFor(descriptor),
            credential_id: null,
            position: { x: 100 + (nodes.length % 4) * 260, y: 80 + Math.floor(nodes.length / 4) * 140 },
        };

        const nextDef: WorkflowDefinition = {
            ...currentDefinition(),
            nodes: [...currentDefinition().nodes, newSpec],
        };
        applyDefinition(nextDef);
        setSelectedNodeId(id);
        setShowInspector(true);
        setRightTab('node');
    }

    function updateSelectedNode(updated: NodeSpec) {
        const nextDef: WorkflowDefinition = {
            ...currentDefinition(),
            nodes: currentDefinition().nodes.map((n) => (n.id === updated.id ? updated : n)),
        };
        applyDefinition(nextDef);
    }

    function deleteNode(nodeId: string) {
        const cur = currentDefinition();
        const nextDef: WorkflowDefinition = {
            ...cur,
            nodes: cur.nodes.filter((n) => n.id !== nodeId),
            edges: cur.edges.filter((e) => e.source !== nodeId && e.target !== nodeId),
        };
        applyDefinition(nextDef);
        if (selectedNodeId === nodeId) {
            setSelectedNodeId(null);
            setRightTab('run');
        }
    }

    function undo() {
        if (historyIndex <= 0) return;
        const prevIdx = historyIndex - 1;
        setHistoryIndex(prevIdx);
        applyDefinition(history[prevIdx], false);
    }

    function redo() {
        if (historyIndex >= history.length - 1) return;
        const nextIdx = historyIndex + 1;
        setHistoryIndex(nextIdx);
        applyDefinition(history[nextIdx], false);
    }

    function autoLayout() {
        applyDefinition(autoLayoutDefinition(currentDefinition()));
    }

    function saveDraft() {
        const defJson = showRawJson ? rawJsonDraft : JSON.stringify(currentDefinition(), null, 2);
        router.put(`/workflows/${workflowId}`, {
            name,
            description: initialDescription,
            draft_definition_json: defJson,
        });
    }

    async function validateDraft() {
        const defJson = showRawJson ? rawJsonDraft : JSON.stringify(currentDefinition(), null, 2);
        const res = await postJson<{ valid: boolean; issues: ValidationIssue[] }>(
            `/workflows/${workflowId}/validations`,
            { draft_definition_json: defJson },
        );
        if (res.ok) {
            setValidationState({ checked: true, valid: res.data.valid, issues: res.data.issues });
        }
    }

    function publishWorkflow() {
        const defJson = showRawJson ? rawJsonDraft : JSON.stringify(currentDefinition(), null, 2);
        router.put(
            `/workflows/${workflowId}`,
            { name, description: initialDescription, draft_definition_json: defJson },
            {
                onSuccess: () => {
                    router.post(`/workflows/${workflowId}/publications`);
                },
            },
        );
    }

    function executeWorkflow(e: FormEvent) {
        e.preventDefault();
        router.post(`/workflows/${workflowId}/executions`, { input_json: execInput });
    }

    async function createWebhook() {
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ webhook_path?: string; signing_secret?: string; message?: string }>(
            `/workflows/${workflowId}/webhooks`,
            { environment: 'production', require_signature: true, response_mode: 'async' },
        );
        if (res.ok && res.data.webhook_path && res.data.signing_secret) {
            setCreatedWebhook({
                webhook_path: res.data.webhook_path,
                signing_secret: res.data.signing_secret,
            });
            setTriggerMsg('HMAC webhook endpoint created. Copy the signing secret now — it is shown once.');
            router.reload({ only: ['webhooks'] });
        } else {
            setTriggerErr(res.data.message ?? `Failed to create webhook (HTTP ${res.status}).`);
        }
    }

    async function createSchedule(e: FormEvent) {
        e.preventDefault();
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ id?: number; message?: string }>(`/workflows/${workflowId}/schedules`, {
            cron_expression: cronExpr,
            timezone,
            overlap_policy: 'skip',
        });
        if (res.ok) {
            setTriggerMsg('Cron schedule registered.');
            router.reload({ only: ['schedules'] });
        } else {
            setTriggerErr(res.data.message ?? `Invalid cron schedule (HTTP ${res.status}).`);
        }
    }

    async function createDomainEvent(e: FormEvent) {
        e.preventDefault();
        if (!eventName.trim()) return;
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ id?: number; message?: string }>(`/workflows/${workflowId}/events`, {
            event_name: eventName.trim(),
        });
        if (res.ok) {
            setEventName('');
            setTriggerMsg('Domain event subscription created.');
            router.reload({ only: ['domainEvents'] });
        } else {
            setTriggerErr(res.data.message ?? `Failed to subscribe domain event (HTTP ${res.status}).`);
        }
    }

    const categories = useMemo(
        () => ['all', ...Array.from(new Set(nodeCatalog.map((n) => n.category))).sort()],
        [nodeCatalog],
    );

    const filteredCatalog = useMemo(() => {
        const q = catalogSearch.trim().toLowerCase();
        return nodeCatalog.filter((item) => {
            if (categoryFilter !== 'all' && item.category !== categoryFilter) return false;
            if (!q) return true;
            return (
                item.name.toLowerCase().includes(q) ||
                item.id.toLowerCase().includes(q) ||
                item.description.toLowerCase().includes(q)
            );
        });
    }, [nodeCatalog, catalogSearch, categoryFilter]);

    const selectedNode = useMemo(
        () => nodes.find((n) => n.id === selectedNodeId)?.data.spec ?? null,
        [nodes, selectedNodeId],
    );
    const selectedDescriptor = useMemo(
        () =>
            selectedNode
                ? nodeCatalog.find((d) => d.id === selectedNode.type && d.version === selectedNode.version)
                : undefined,
        [selectedNode, nodeCatalog],
    );
    const selectedExecution = useMemo(
        () => latestNodeExecutions.find((e) => e.node_id === selectedNodeId),
        [latestNodeExecutions, selectedNodeId],
    );

    const triggerCount = webhooks.length + schedules.length + domainEvents.length;

    return (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
            {/* Full-Width Desktop IDE Toolbar */}
            <div className="flex shrink-0 items-center justify-between gap-3 border-b border-zinc-200 bg-white px-4 py-2 dark:border-zinc-800 dark:bg-zinc-900">
                <div className="flex min-w-0 flex-1 items-center gap-2.5">
                    <button
                        type="button"
                        onClick={() => setShowCatalog((v) => !v)}
                        title="Toggle Node Catalog"
                        className={`shrink-0 rounded border px-2 py-1 text-xs ${
                            showCatalog
                                ? 'border-emerald-500/50 bg-emerald-500/10 text-emerald-400'
                                : 'border-zinc-700 text-zinc-400 hover:text-zinc-200'
                        }`}
                    >
                        Nodes
                    </button>
                    <input
                        aria-label="Workflow name"
                        type="text"
                        disabled={!canUpdate}
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        className="min-w-52 max-w-lg flex-1 rounded border border-zinc-300 bg-transparent px-2.5 py-1 text-sm font-semibold dark:border-zinc-700"
                    />
                    <span className="shrink-0 rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300">
                        {initialStatus}
                    </span>
                    <span className="hidden shrink-0 font-mono text-[11px] text-zinc-500 xl:inline">
                        {nodes.length} nodes · {edges.length} edges
                    </span>
                    {validationState.checked && (
                        <span
                            data-testid="validation-badge"
                            className={`shrink-0 rounded px-2 py-0.5 text-[11px] font-medium ${
                                validationState.valid
                                    ? 'bg-emerald-500/20 text-emerald-300'
                                    : 'bg-red-500/20 text-red-300'
                            }`}
                        >
                            {validationState.valid
                                ? 'Valid DAG'
                                : `${validationState.issues.length} validation issue(s)`}
                        </span>
                    )}
                </div>

                <div className="flex shrink-0 items-center gap-1.5 text-xs">
                    <button
                        type="button"
                        onClick={undo}
                        disabled={historyIndex <= 0}
                        className="rounded border border-zinc-700 px-2 py-1 disabled:opacity-40"
                    >
                        Undo
                    </button>
                    <button
                        type="button"
                        onClick={redo}
                        disabled={historyIndex >= history.length - 1}
                        className="rounded border border-zinc-700 px-2 py-1 disabled:opacity-40"
                    >
                        Redo
                    </button>
                    <button
                        type="button"
                        onClick={autoLayout}
                        className="rounded border border-zinc-700 px-2.5 py-1 hover:border-emerald-500"
                    >
                        Auto-Layout
                    </button>
                    <button
                        type="button"
                        onClick={() => {
                            if (!showRawJson) {
                                setRawJsonDraft(JSON.stringify(currentDefinition(), null, 2));
                            } else {
                                try {
                                    const parsed = JSON.parse(rawJsonDraft) as WorkflowDefinition;
                                    applyDefinition(parsed);
                                } catch {
                                    // keep draft visible if user has invalid json
                                }
                            }
                            setShowRawJson((v) => !v);
                        }}
                        className="rounded border border-zinc-700 px-2.5 py-1"
                    >
                        {showRawJson ? 'Visual Canvas' : 'JSON View'}
                    </button>
                    <a
                        href={`/workflows/${workflowId}/export`}
                        className="rounded border border-zinc-700 px-2.5 py-1 hover:border-emerald-500"
                    >
                        Export JSON
                    </a>
                    <button
                        type="button"
                        onClick={() => void validateDraft()}
                        className="rounded border border-sky-500/50 px-2.5 py-1 text-sky-400 hover:bg-sky-500/10"
                    >
                        Validate
                    </button>
                    {canUpdate && (
                        <button
                            type="button"
                            onClick={saveDraft}
                            className="rounded border border-emerald-500 px-2.5 py-1 font-medium text-emerald-400"
                        >
                            Save Draft
                        </button>
                    )}
                    {canPublish && (
                        <button
                            type="button"
                            onClick={publishWorkflow}
                            className="rounded bg-emerald-500 px-3 py-1 font-medium text-zinc-950 hover:bg-emerald-400"
                        >
                            Publish
                        </button>
                    )}
                    <button
                        type="button"
                        onClick={() => setShowInspector((v) => !v)}
                        title="Toggle Inspector Panel"
                        className={`rounded border px-2 py-1 ${
                            showInspector
                                ? 'border-emerald-500/50 bg-emerald-500/10 text-emerald-400'
                                : 'border-zinc-700 text-zinc-400 hover:text-zinc-200'
                        }`}
                    >
                        Inspector
                    </button>
                </div>
            </div>

            {(serverValidationError || (validationState.checked && !validationState.valid)) && (
                <div
                    role="alert"
                    className="shrink-0 border-b border-red-500/40 bg-red-500/10 px-4 py-2 text-xs text-red-300"
                >
                    {serverValidationError && <p>{serverValidationError}</p>}
                    {validationState.issues.map((issue, idx) => (
                        <p key={`${issue.code}-${idx}`}>
                            <span className="font-mono">{issue.path}</span>: {issue.message}
                        </p>
                    ))}
                </div>
            )}

            {/* Full-Bleed 3-Pane Studio Workspace */}
            <div className="flex min-h-0 flex-1 overflow-hidden">
                {/* Left Sidebar: Compact Scrollable Node Catalog */}
                {showCatalog && (
                    <aside className="flex w-72 shrink-0 flex-col border-r border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                        <div className="shrink-0 border-b border-zinc-200 p-3 dark:border-zinc-800">
                            <div className="flex items-center justify-between">
                                <h2 className="text-[11px] font-semibold uppercase tracking-wide text-zinc-400">
                                    Node Catalog ({filteredCatalog.length})
                                </h2>
                            </div>
                            <input
                                type="search"
                                placeholder="Search nodes..."
                                value={catalogSearch}
                                onChange={(e) => setCatalogSearch(e.target.value)}
                                className="mt-2 w-full rounded border border-zinc-300 bg-transparent px-2.5 py-1 text-xs dark:border-zinc-700 dark:bg-zinc-950"
                            />
                            <div className="mt-2 flex flex-wrap gap-1">
                                {categories.map((cat) => (
                                    <button
                                        key={cat}
                                        type="button"
                                        onClick={() => setCategoryFilter(cat)}
                                        className={`rounded px-1.5 py-0.5 text-[10px] uppercase ${
                                            categoryFilter === cat
                                                ? 'bg-emerald-500 font-medium text-zinc-950'
                                                : 'bg-zinc-800 text-zinc-400 hover:text-zinc-200'
                                        }`}
                                    >
                                        {cat}
                                    </button>
                                ))}
                            </div>
                        </div>

                        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto p-2.5">
                            {filteredCatalog.map((item) => (
                                <button
                                    key={`${item.id}@${item.version}`}
                                    type="button"
                                    disabled={!canUpdate}
                                    data-testid={`add-node-${item.id}`}
                                    onClick={() => addNodeFromCatalog(item)}
                                    className="w-full rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-2 text-left transition hover:border-emerald-500/60 disabled:opacity-50 dark:border-zinc-800 dark:bg-zinc-950/70"
                                >
                                    <div className="flex items-center justify-between gap-2 text-xs font-medium">
                                        <span className="truncate">{item.name}</span>
                                        <span className="shrink-0 font-mono text-[10px] text-emerald-400">+ Add</span>
                                    </div>
                                    <p className="mt-0.5 line-clamp-1 text-[11px] text-zinc-400">{item.description}</p>
                                </button>
                            ))}
                        </div>
                    </aside>
                )}

                {/* Center: Full-Viewport React Flow Visual Canvas OR Raw JSON */}
                <section className="relative min-w-0 flex-1 bg-zinc-950">
                    {showRawJson ? (
                        <textarea
                            aria-label="Raw workflow JSON"
                            value={rawJsonDraft}
                            onChange={(e) => setRawJsonDraft(e.target.value)}
                            className="h-full w-full resize-none bg-zinc-950 p-4 font-mono text-xs text-emerald-300 focus:outline-none"
                        />
                    ) : (
                        <ReactFlow
                            nodes={nodes}
                            edges={edges}
                            nodeTypes={NODE_TYPES}
                            onNodesChange={onNodesChange}
                            onEdgesChange={onEdgesChange}
                            onConnect={onConnect}
                            onNodeClick={(_event, node) => {
                                setSelectedNodeId(node.id);
                                setShowInspector(true);
                                setRightTab('node');
                            }}
                            onPaneClick={() => setSelectedNodeId(null)}
                            fitView
                            fitViewOptions={{ padding: 0.16 }}
                            minZoom={0.2}
                            maxZoom={2}
                        >
                            <Background gap={20} size={1} color="#27272a" />
                            <Controls />
                            <MiniMap
                                nodeColor="#10b981"
                                maskColor="rgba(9,9,11,0.75)"
                                style={{ backgroundColor: '#09090b', border: '1px solid #27272a' }}
                            />
                        </ReactFlow>
                    )}
                </section>

                {/* Right Sidebar: Tabbed Inspector (Run & History | Node Config | Triggers) */}
                {showInspector && (
                    <aside className="flex w-[340px] shrink-0 flex-col border-l border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                        <div className="grid shrink-0 grid-cols-3 border-b border-zinc-200 text-xs dark:border-zinc-800">
                            <button
                                type="button"
                                onClick={() => setRightTab('run')}
                                className={`px-2 py-2 font-medium transition ${
                                    rightTab === 'run'
                                        ? 'border-b-2 border-emerald-500 text-emerald-400'
                                        : 'text-zinc-400 hover:text-zinc-200'
                                }`}
                            >
                                Run & Runs
                            </button>
                            <button
                                type="button"
                                onClick={() => setRightTab('node')}
                                className={`px-2 py-2 font-medium transition ${
                                    rightTab === 'node'
                                        ? 'border-b-2 border-emerald-500 text-emerald-400'
                                        : 'text-zinc-400 hover:text-zinc-200'
                                }`}
                            >
                                Node{selectedNode ? ' ●' : ''}
                            </button>
                            <button
                                type="button"
                                onClick={() => setRightTab('triggers')}
                                className={`px-2 py-2 font-medium transition ${
                                    rightTab === 'triggers'
                                        ? 'border-b-2 border-emerald-500 text-emerald-400'
                                        : 'text-zinc-400 hover:text-zinc-200'
                                }`}
                            >
                                Triggers ({triggerCount})
                            </button>
                        </div>

                        <div className="min-h-0 flex-1 overflow-y-auto p-4 text-xs">
                            {rightTab === 'node' &&
                                (selectedNode ? (
                                    <NodeConfigPanel
                                        key={selectedNode.id}
                                        node={selectedNode}
                                        descriptor={selectedDescriptor}
                                        credentials={credentials}
                                        nodeExecution={selectedExecution}
                                        canUpdate={canUpdate}
                                        onChange={updateSelectedNode}
                                        onDelete={deleteNode}
                                    />
                                ) : (
                                    <p className="text-zinc-500">
                                        Click any node on the canvas to edit parameters, vaulted credentials, retries,
                                        and inspect its last execution input/output.
                                    </p>
                                ))}

                            {rightTab === 'run' && (
                                <div className="space-y-5">
                                    {canExecute && publishedVersionId ? (
                                        <div>
                                            <h3 className="text-sm font-semibold">Execute Published Version</h3>
                                            <form onSubmit={executeWorkflow} className="mt-2 space-y-2">
                                                <textarea
                                                    aria-label="Execution input JSON"
                                                    rows={4}
                                                    value={execInput}
                                                    onChange={(e) => setExecInput(e.target.value)}
                                                    className="w-full rounded border border-zinc-700 bg-zinc-950 p-2 font-mono text-[11px] text-emerald-300"
                                                />
                                                <button
                                                    type="submit"
                                                    className="w-full rounded bg-emerald-500 px-3 py-1.5 font-medium text-zinc-950 hover:bg-emerald-400"
                                                >
                                                    Run Workflow
                                                </button>
                                            </form>
                                        </div>
                                    ) : (
                                        <p className="rounded border border-zinc-800 bg-zinc-950/60 p-3 text-zinc-400">
                                            Publish this workflow first to create an immutable version and execute it.
                                        </p>
                                    )}

                                    <div>
                                        <h3 className="text-sm font-semibold">Version History ({versions.length})</h3>
                                        <ul className="mt-2 space-y-1.5">
                                            {versions.length === 0 ? (
                                                <li className="text-zinc-500">Not published yet.</li>
                                            ) : (
                                                versions.map((ver) => (
                                                    <li key={ver.id} className="flex items-center justify-between">
                                                        <span className="font-mono text-emerald-400">
                                                            v{ver.version_number}
                                                        </span>
                                                        <span className="font-mono text-[10px] text-zinc-500">
                                                            {ver.definition_sha256.slice(0, 12)}
                                                        </span>
                                                    </li>
                                                ))
                                            )}
                                        </ul>
                                    </div>

                                    <div>
                                        <h3 className="text-sm font-semibold">
                                            Recent Executions ({executions.length})
                                        </h3>
                                        <ul className="mt-2 space-y-1.5">
                                            {executions.length === 0 ? (
                                                <li className="text-zinc-500">No executions yet.</li>
                                            ) : (
                                                executions.map((ex) => (
                                                    <li key={ex.id} className="flex items-center justify-between">
                                                        <Link
                                                            href={`/executions/${ex.id}`}
                                                            className="text-emerald-400 hover:underline"
                                                        >
                                                            Run #{ex.id}
                                                        </Link>
                                                        <span className="font-mono text-zinc-400">{ex.status}</span>
                                                    </li>
                                                ))
                                            )}
                                        </ul>
                                    </div>
                                </div>
                            )}

                            {rightTab === 'triggers' && (
                                <div className="space-y-4">
                                    {triggerMsg && (
                                        <p className="rounded border border-emerald-500/40 bg-emerald-500/10 p-2 text-emerald-300">
                                            {triggerMsg}
                                        </p>
                                    )}
                                    {triggerErr && (
                                        <p className="rounded border border-red-500/40 bg-red-500/10 p-2 text-red-300">
                                            {triggerErr}
                                        </p>
                                    )}
                                    {createdWebhook && (
                                        <div className="rounded border border-amber-500/40 bg-amber-500/10 p-2.5 font-mono text-[11px] text-amber-200">
                                            <div className="break-all">POST {createdWebhook.webhook_path}</div>
                                            <div className="mt-1 break-all">
                                                Secret: {createdWebhook.signing_secret}
                                            </div>
                                        </div>
                                    )}

                                    <div className="space-y-2 rounded-md border border-zinc-800 p-3">
                                        <div className="flex items-center justify-between">
                                            <h3 className="font-semibold">HMAC Webhooks ({webhooks.length})</h3>
                                            {canUpdate && (
                                                <button
                                                    type="button"
                                                    onClick={() => void createWebhook()}
                                                    className="rounded bg-emerald-500 px-2 py-0.5 text-[11px] font-medium text-zinc-950"
                                                >
                                                    + New
                                                </button>
                                            )}
                                        </div>
                                        {webhooks.length === 0 ? (
                                            <p className="text-zinc-500">No webhook endpoints bound.</p>
                                        ) : (
                                            <ul className="space-y-1 font-mono text-[10px] text-zinc-300">
                                                {webhooks.map((wh) => (
                                                    <li key={wh.id} className="break-all">
                                                        POST /api/webhooks/{wh.path_token}
                                                    </li>
                                                ))}
                                            </ul>
                                        )}
                                    </div>

                                    <div className="space-y-2 rounded-md border border-zinc-800 p-3">
                                        <h3 className="font-semibold">Cron Schedules ({schedules.length})</h3>
                                        {canUpdate && (
                                            <form onSubmit={createSchedule} className="space-y-1.5">
                                                <div className="flex gap-1.5">
                                                    <input
                                                        type="text"
                                                        value={cronExpr}
                                                        onChange={(e) => setCronExpr(e.target.value)}
                                                        placeholder="*/15 * * * *"
                                                        className="min-w-0 flex-1 rounded border border-zinc-700 bg-transparent px-2 py-1 font-mono text-[11px]"
                                                    />
                                                    <input
                                                        type="text"
                                                        value={timezone}
                                                        onChange={(e) => setTimezone(e.target.value)}
                                                        placeholder="UTC"
                                                        className="w-24 rounded border border-zinc-700 bg-transparent px-2 py-1 text-[11px]"
                                                    />
                                                </div>
                                                <button
                                                    type="submit"
                                                    className="w-full rounded border border-emerald-500 py-1 text-[11px] text-emerald-400"
                                                >
                                                    Add Cron Schedule
                                                </button>
                                            </form>
                                        )}
                                        {schedules.length === 0 ? (
                                            <p className="text-zinc-500">No schedules configured.</p>
                                        ) : (
                                            <ul className="space-y-1 font-mono text-[10px] text-zinc-300">
                                                {schedules.map((sc) => (
                                                    <li key={sc.id}>
                                                        {sc.cron_expression} ({sc.timezone})
                                                    </li>
                                                ))}
                                            </ul>
                                        )}
                                    </div>

                                    <div className="space-y-2 rounded-md border border-zinc-800 p-3">
                                        <h3 className="font-semibold">Domain Events ({domainEvents.length})</h3>
                                        {canUpdate && (
                                            <form onSubmit={createDomainEvent} className="flex gap-1.5">
                                                <input
                                                    type="text"
                                                    value={eventName}
                                                    onChange={(e) => setEventName(e.target.value)}
                                                    placeholder="OrderCreated"
                                                    className="min-w-0 flex-1 rounded border border-zinc-700 bg-transparent px-2 py-1 font-mono text-[11px]"
                                                />
                                                <button
                                                    type="submit"
                                                    className="rounded border border-emerald-500 px-2.5 py-1 text-[11px] text-emerald-400"
                                                >
                                                    Add
                                                </button>
                                            </form>
                                        )}
                                        {domainEvents.length === 0 ? (
                                            <p className="text-zinc-500">No domain event triggers bound.</p>
                                        ) : (
                                            <ul className="space-y-1 font-mono text-[10px] text-zinc-300">
                                                {domainEvents.map((ev) => (
                                                    <li key={ev.id}>{ev.event_name}</li>
                                                ))}
                                            </ul>
                                        )}
                                    </div>
                                </div>
                            )}
                        </div>
                    </aside>
                )}
            </div>
        </div>
    );
}
