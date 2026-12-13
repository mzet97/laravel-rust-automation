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
    canUpdate: boolean;
    canPublish: boolean;
    canExecute: boolean;
    serverValidationError?: string;
}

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
            setEdges((eds) => {
                const updatedEdges = addEdge(
                    {
                        ...connection,
                        label:
                            connection.sourceHandle && connection.sourceHandle !== 'output'
                                ? connection.sourceHandle
                                : undefined,
                    },
                    eds,
                );
                const nextDef = flowToDefinition(initialDefinition, nodes, updatedEdges);
                pushHistory(nextDef);
                return updatedEdges;
            });
        },
        [canUpdate, initialDefinition, nodes, pushHistory, setEdges],
    );

    function addNodeFromCatalog(descriptor: NodeDescriptor) {
        if (!canUpdate) return;
        const base = descriptor.id.replace(/[^a-zA-Z0-9_]/g, '_');
        let idx = nodes.length + 1;
        let id = `${base}_${idx}`;
        const existing = new Set(nodes.map((n) => n.id));
        while (existing.has(id)) {
            idx += 1;
            id = `${base}_${idx}`;
        }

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
        if (selectedNodeId === nodeId) setSelectedNodeId(null);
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
        const xsrfCookie = document.cookie
            .split('; ')
            .find((c) => c.startsWith('XSRF-TOKEN='))
            ?.split('=')[1];
        const response = await fetch(`/workflows/${workflowId}/validations`, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                Accept: 'application/json',
                ...(xsrfCookie ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrfCookie) } : {}),
            },
            body: JSON.stringify({ draft_definition_json: defJson }),
        });
        if (response.ok) {
            const payload = (await response.json()) as { valid: boolean; issues: ValidationIssue[] };
            setValidationState({ checked: true, valid: payload.valid, issues: payload.issues });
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

    const categories = useMemo(
        () => ['all', ...Array.from(new Set(nodeCatalog.map((n) => n.category)))],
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

    return (
        <div className="space-y-4">
            {/* Top Bar */}
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-zinc-200 bg-white px-4 py-3 dark:border-zinc-800 dark:bg-zinc-900">
                <div className="flex items-center gap-3">
                    <input
                        aria-label="Workflow name"
                        type="text"
                        disabled={!canUpdate}
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        className="rounded border border-zinc-300 bg-transparent px-2.5 py-1 text-sm font-semibold dark:border-zinc-700"
                    />
                    <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300">
                        {initialStatus}
                    </span>
                    {validationState.checked && (
                        <span
                            data-testid="validation-badge"
                            className={`rounded px-2 py-0.5 text-[11px] font-medium ${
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

                <div className="flex flex-wrap items-center gap-2 text-xs">
                    <button
                        type="button"
                        onClick={undo}
                        disabled={historyIndex <= 0}
                        className="rounded border border-zinc-700 px-2.5 py-1 disabled:opacity-40"
                    >
                        Undo
                    </button>
                    <button
                        type="button"
                        onClick={redo}
                        disabled={historyIndex >= history.length - 1}
                        className="rounded border border-zinc-700 px-2.5 py-1 disabled:opacity-40"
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
                            className="rounded border border-emerald-500 px-3 py-1 font-medium text-emerald-400"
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
                </div>
            </div>

            {(serverValidationError || (validationState.checked && !validationState.valid)) && (
                <div
                    role="alert"
                    className="rounded-lg border border-red-500/40 bg-red-500/10 p-3 text-xs text-red-300"
                >
                    {serverValidationError && <p>{serverValidationError}</p>}
                    {validationState.issues.map((issue, idx) => (
                        <p key={`${issue.code}-${idx}`}>
                            <span className="font-mono">{issue.path}</span>: {issue.message}
                        </p>
                    ))}
                </div>
            )}

            {/* Main Studio Grid */}
            <div className="grid gap-4 lg:grid-cols-12">
                {/* Left: Node Catalog */}
                <aside className="rounded-lg border border-zinc-200 bg-white p-3 lg:col-span-3 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-xs font-semibold uppercase tracking-wide text-zinc-400">Node Catalog</h2>
                    <input
                        type="search"
                        placeholder="Search nodes..."
                        value={catalogSearch}
                        onChange={(e) => setCatalogSearch(e.target.value)}
                        className="mt-2 w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs"
                    />
                    <div className="mt-2 flex flex-wrap gap-1">
                        {categories.map((cat) => (
                            <button
                                key={cat}
                                type="button"
                                onClick={() => setCategoryFilter(cat)}
                                className={`rounded px-2 py-0.5 text-[10px] uppercase ${
                                    categoryFilter === cat
                                        ? 'bg-emerald-500 text-zinc-950'
                                        : 'bg-zinc-800 text-zinc-400'
                                }`}
                            >
                                {cat}
                            </button>
                        ))}
                    </div>
                    <div className="mt-3 space-y-2">
                        {filteredCatalog.map((item) => (
                            <button
                                key={`${item.id}@${item.version}`}
                                type="button"
                                disabled={!canUpdate}
                                data-testid={`add-node-${item.id}`}
                                onClick={() => addNodeFromCatalog(item)}
                                className="w-full rounded-md border border-zinc-800 bg-zinc-950/70 p-2.5 text-left transition hover:border-emerald-500/60 disabled:opacity-50"
                            >
                                <div className="flex items-center justify-between text-xs font-medium">
                                    <span>{item.name}</span>
                                    <span className="font-mono text-[10px] text-emerald-400">+ Add</span>
                                </div>
                                <p className="mt-0.5 text-[11px] text-zinc-400">{item.description}</p>
                            </button>
                        ))}
                    </div>
                </aside>

                {/* Center: React Flow Visual Canvas OR Raw JSON */}
                <section className="h-[580px] overflow-hidden rounded-lg border border-zinc-200 bg-zinc-950 lg:col-span-6 dark:border-zinc-800">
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
                            onNodeClick={(_event, node) => setSelectedNodeId(node.id)}
                            onPaneClick={() => setSelectedNodeId(null)}
                            fitView
                        >
                            <Background gap={18} size={1} color="#27272a" />
                            <Controls />
                            <MiniMap nodeColor="#10b981" maskColor="rgba(9,9,11,0.75)" />
                        </ReactFlow>
                    )}
                </section>

                {/* Right: Node Config Panel OR Execution & Versions */}
                <aside className="max-h-[580px] overflow-y-auto rounded-lg border border-zinc-200 bg-white p-4 lg:col-span-3 dark:border-zinc-800 dark:bg-zinc-900">
                    {selectedNode ? (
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
                        <div className="space-y-5 text-xs">
                            {canExecute && publishedVersionId && (
                                <div>
                                    <h3 className="text-sm font-semibold">Execute Published Version</h3>
                                    <form onSubmit={executeWorkflow} className="mt-2 space-y-2">
                                        <textarea
                                            aria-label="Execution input JSON"
                                            rows={3}
                                            value={execInput}
                                            onChange={(e) => setExecInput(e.target.value)}
                                            className="w-full rounded border border-zinc-700 bg-zinc-950 p-2 font-mono text-[11px]"
                                        />
                                        <button
                                            type="submit"
                                            className="w-full rounded bg-emerald-500 px-3 py-1.5 font-medium text-zinc-950 hover:bg-emerald-400"
                                        >
                                            Run Workflow
                                        </button>
                                    </form>
                                </div>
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
                                                    {ver.definition_sha256.slice(0, 10)}
                                                </span>
                                            </li>
                                        ))
                                    )}
                                </ul>
                            </div>

                            <div>
                                <h3 className="text-sm font-semibold">Recent Executions ({executions.length})</h3>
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

                            <p className="text-[11px] text-zinc-500">
                                Click any node on the canvas to configure parameters, credentials, retries, or inspect
                                its latest input/output.
                            </p>
                        </div>
                    )}
                </aside>
            </div>
        </div>
    );
}
