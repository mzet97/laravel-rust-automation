import type { Edge, Node } from '@xyflow/react';
import type { EdgeSpec, NodeDescriptor, NodeExecutionRow, NodeSpec, WorkflowDefinition } from './types';

export interface StudioNodeData extends Record<string, unknown> {
    spec: NodeSpec;
    descriptor?: NodeDescriptor;
    executionStatus?: string;
}

export function definitionToFlow(
    definition: WorkflowDefinition,
    catalog: NodeDescriptor[],
    nodeExecutions: NodeExecutionRow[],
): { nodes: Node<StudioNodeData>[]; edges: Edge[] } {
    const descMap = new Map(catalog.map((d) => [`${d.id}@${d.version}`, d]));
    const execMap = new Map(nodeExecutions.map((e) => [e.node_id, e.status]));

    const nodes: Node<StudioNodeData>[] = definition.nodes.map((spec, idx) => ({
        id: spec.id,
        type: 'automationNode',
        position: spec.position ?? { x: 80 + idx * 260, y: 120 },
        data: {
            spec,
            descriptor: descMap.get(`${spec.type}@${spec.version}`),
            executionStatus: execMap.get(spec.id),
        },
    }));

    const edges: Edge[] = definition.edges.map((edge, idx) => ({
        id: `e-${edge.source}-${edge.source_port}-${edge.target}-${edge.target_port}-${idx}`,
        source: edge.source,
        sourceHandle: edge.source_port,
        target: edge.target,
        targetHandle: edge.target_port,
        label: edge.source_port !== 'output' ? edge.source_port : undefined,
        animated: execMap.get(edge.source) === 'completed' && execMap.get(edge.target) === 'completed',
    }));

    return { nodes, edges };
}

export function flowToDefinition(
    current: WorkflowDefinition,
    nodes: Node<StudioNodeData>[],
    edges: Edge[],
): WorkflowDefinition {
    const nodeSpecs: NodeSpec[] = nodes.map((node) => ({
        ...node.data.spec,
        position: {
            x: Math.round(node.position.x),
            y: Math.round(node.position.y),
        },
    }));

    const edgeSpecs: EdgeSpec[] = edges.map((edge) => ({
        source: edge.source,
        source_port: edge.sourceHandle ?? 'output',
        target: edge.target,
        target_port: edge.targetHandle ?? 'input',
    }));

    return {
        schema_version: current.schema_version || 1,
        nodes: nodeSpecs,
        edges: edgeSpecs,
        policies: current.policies,
    };
}

/** Deterministic layered DAG auto-layout (left-to-right topological columns). */
export function autoLayoutDefinition(definition: WorkflowDefinition): WorkflowDefinition {
    const inDegree = new Map<string, number>();
    const outgoing = new Map<string, string[]>();
    for (const node of definition.nodes) {
        inDegree.set(node.id, 0);
        outgoing.set(node.id, []);
    }
    for (const edge of definition.edges) {
        if (outgoing.has(edge.source) && inDegree.has(edge.target)) {
            outgoing.get(edge.source)?.push(edge.target);
            inDegree.set(edge.target, (inDegree.get(edge.target) ?? 0) + 1);
        }
    }

    const layer = new Map<string, number>();
    const queue: string[] = [];
    for (const [id, deg] of inDegree.entries()) {
        if (deg === 0) {
            queue.push(id);
            layer.set(id, 0);
        }
    }

    while (queue.length > 0) {
        const current = queue.shift();
        if (!current) continue;
        const curLayer = layer.get(current) ?? 0;
        for (const next of outgoing.get(current) ?? []) {
            layer.set(next, Math.max(layer.get(next) ?? 0, curLayer + 1));
            const rem = (inDegree.get(next) ?? 1) - 1;
            inDegree.set(next, rem);
            if (rem === 0) queue.push(next);
        }
    }

    const buckets = new Map<number, string[]>();
    for (const node of definition.nodes) {
        const col = layer.get(node.id) ?? 0;
        const list = buckets.get(col) ?? [];
        list.push(node.id);
        buckets.set(col, list);
    }

    const positions = new Map<string, { x: number; y: number }>();
    for (const [col, ids] of buckets.entries()) {
        ids.forEach((id, row) => {
            positions.set(id, { x: 60 + col * 290, y: 60 + row * 150 });
        });
    }

    return {
        ...definition,
        nodes: definition.nodes.map((node) => ({
            ...node,
            position: positions.get(node.id) ?? node.position ?? { x: 60, y: 60 },
        })),
    };
}
