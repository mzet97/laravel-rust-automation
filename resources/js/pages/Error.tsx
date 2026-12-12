import { Head } from '@inertiajs/react';

interface ErrorProps {
    status: number;
    message?: string;
}

export default function ErrorPage({ status, message }: ErrorProps) {
    return (
        <>
            <Head title={`Error ${status}`} />
            <main className="mx-auto flex min-h-screen max-w-xl flex-col items-center justify-center px-6 text-center">
                <p className="font-mono text-sm text-emerald-400">{status}</p>
                <h1 className="mt-2 text-2xl font-semibold text-zinc-100">
                    {message ?? 'An unexpected error occurred.'}
                </h1>
            </main>
        </>
    );
}
