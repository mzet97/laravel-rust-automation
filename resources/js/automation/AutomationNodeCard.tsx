import { Handle, type Node, type NodeProps, Position } from '@xyflow/react';
import type { StudioNodeData } from './graphMapper';

const CATEGORY_COLORS: Record<string, string> = {
    trigger: 'border-emerald-500/60 bg-emerald-500/10 text-emerald-300',
    flow: 'border-amber-500/60 bg-amber-500/10 text-amber-300',
    data: 'border-sky-500/60 bg-sky-500/10 text-sky-300',
    network: 'border-violet-500/60 bg-violet-500/10 text-violet-300',
    ai: 'border-fuchsia-500/60 bg-fuchsia-500/10 text-fuchsia-300',
};

const STATUS_BADGE: Record<string, string> = {
    completed: 'bg-emerald-500/20 text-emerald-300 border-emerald-500/40',
    failed: 'bg-red-500/20 text-red-300 border-red-500/40',
    skipped: 'bg-zinc-700/50 text-zinc-400 border-zinc-600',
    running: 'bg-sky-500/20 text-sky-300 border-sky-500/40',
    retrying: 'bg-amber-500/20 text-amber-300 border-amber-500/40',
};

export default function AutomationNodeCard({ data, selected }: NodeProps<Node<StudioNodeData>>) {
    const { spec, descriptor, executionStatus } = data;
    const category = descriptor?.category ?? 'data';
    const inputPorts = descriptor?.input_ports ?? (category === 'trigger' ? [] : [{ name: 'input', label: 'Input' }]);
    const outputPorts = descriptor?.output_ports ?? [{ name: 'output', label: 'Output' }];

    return (
        <div
            data-testid={`studio-node-${spec.id}`}
            className={`min-w-[210px] rounded-lg border bg-zinc-900 px-3.5 py-2.5 text-zinc-100 shadow-lg transition ${
                selected ? 'border-emerald-400 ring-2 ring-emerald-500/40' : 'border-zinc-700'
            }`}
        >
            {inputPorts.map((port, idx) => (
                <Handle
                    key={port.name}
                    id={port.name}
                    type="target"
                    position={Position.Left}
                    style={{ top: `${((idx + 1) / (inputPorts.length + 1)) * 100}%` }}
                    className="!h-2.5 !w-2.5 !border-zinc-900 !bg-zinc-300"
                />
            ))}

            <div className="flex items-center justify-between gap-2">
                <span
                    className={`rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase ${
                        CATEGORY_COLORS[category] ?? 'border-zinc-600 bg-zinc-800 text-zinc-300'
                    }`}
                >
                    {category}
                </span>
                {executionStatus && (
                    <span
                        className={`rounded border px-1.5 py-0.5 font-mono text-[10px] ${
                            STATUS_BADGE[executionStatus] ?? 'border-zinc-700 bg-zinc-800 text-zinc-300'
                        }`}
                    >
                        {executionStatus}
                    </span>
                )}
            </div>

            <p className="mt-1.5 text-xs font-semibold text-zinc-100">{spec.label || descriptor?.name || spec.type}</p>
            <p className="font-mono text-[10px] text-zinc-400">
                {spec.id} · {spec.type}
            </p>

            {outputPorts.map((port, idx) => (
                <Handle
                    key={port.name}
                    id={port.name}
                    type="source"
                    position={Position.Right}
                    style={{ top: `${((idx + 1) / (outputPorts.length + 1)) * 100}%` }}
                    className={`!h-2.5 !w-2.5 !border-zinc-900 ${
                        port.name === 'true'
                            ? '!bg-emerald-400'
                            : port.name === 'false'
                              ? '!bg-amber-400'
                              : '!bg-emerald-300'
                    }`}
                />
            ))}
        </div>
    );
}
