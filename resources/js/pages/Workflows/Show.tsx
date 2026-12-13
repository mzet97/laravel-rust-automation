import { Head, usePage } from '@inertiajs/react';
import { useMemo } from 'react';
import type {
    CredentialSummary,
    ExecutionSummary,
    NodeDescriptor,
    NodeExecutionRow,
    WorkflowDefinition,
} from '@/automation/types';
import WorkflowStudio from '@/automation/WorkflowStudio';
import AppLayout from '@/layouts/AppLayout';

interface WorkflowRecord {
    id: number;
    name: string;
    description: string | null;
    status: string;
    draft_definition_json: string;
    published_version_id: number | null;
}

interface VersionRecord {
    id: number;
    version_number: number;
    definition_sha256: string;
    created_at: string;
}

interface WorkflowShowProps {
    workflow: WorkflowRecord;
    versions: VersionRecord[];
    executions: ExecutionSummary[];
    latestNodeExecutions: NodeExecutionRow[];
    credentials: CredentialSummary[];
    nodeCatalog: NodeDescriptor[];
    canUpdate: boolean;
    canPublish: boolean;
    canExecute: boolean;
}

export default function WorkflowShow({
    workflow,
    versions,
    executions,
    latestNodeExecutions,
    credentials,
    nodeCatalog,
    canUpdate,
    canPublish,
    canExecute,
}: WorkflowShowProps) {
    const page = usePage<{ errors?: { draft_definition_json?: string } }>();
    const parsedDefinition = useMemo<WorkflowDefinition>(() => {
        try {
            return JSON.parse(workflow.draft_definition_json) as WorkflowDefinition;
        } catch {
            return { schema_version: 1, nodes: [], edges: [] };
        }
    }, [workflow.draft_definition_json]);

    return (
        <AppLayout title={`Studio · ${workflow.name}`}>
            <Head title={`Studio · ${workflow.name}`} />
            <WorkflowStudio
                workflowId={workflow.id}
                initialName={workflow.name}
                initialDescription={workflow.description ?? ''}
                initialStatus={workflow.status}
                initialDefinition={parsedDefinition}
                publishedVersionId={workflow.published_version_id}
                versions={versions}
                executions={executions}
                latestNodeExecutions={latestNodeExecutions}
                credentials={credentials}
                nodeCatalog={nodeCatalog}
                canUpdate={canUpdate}
                canPublish={canPublish}
                canExecute={canExecute}
                serverValidationError={page.props.errors?.draft_definition_json}
            />
        </AppLayout>
    );
}
