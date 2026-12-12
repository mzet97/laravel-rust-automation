import { Head, Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

export default function Login() {
    const form = useForm({ email: '', password: '', remember: false });

    function submit(e: FormEvent) {
        e.preventDefault();
        form.post('/login');
    }

    return (
        <>
            <Head title="Sign in" />
            <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Sign in</h1>
                <p className="mt-1 text-sm text-zinc-400">Multi-factor authentication is required after sign-in.</p>
                <form onSubmit={submit} className="mt-6 space-y-4">
                    <div>
                        <label htmlFor="email" className="block text-sm font-medium">
                            Email
                        </label>
                        <input
                            id="email"
                            type="email"
                            required
                            autoComplete="username"
                            value={form.data.email}
                            onChange={(e) => form.setData('email', e.target.value)}
                            className="mt-1 w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm"
                        />
                        {form.errors.email && <p className="mt-1 text-xs text-red-400">{form.errors.email}</p>}
                    </div>
                    <div>
                        <label htmlFor="password" className="block text-sm font-medium">
                            Password
                        </label>
                        <input
                            id="password"
                            type="password"
                            required
                            autoComplete="current-password"
                            value={form.data.password}
                            onChange={(e) => form.setData('password', e.target.value)}
                            className="mt-1 w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm"
                        />
                        {form.errors.password && <p className="mt-1 text-xs text-red-400">{form.errors.password}</p>}
                    </div>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="w-full rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                        Continue to MFA
                    </button>
                </form>
                <div className="mt-4 flex justify-between text-xs text-zinc-400">
                    <Link href="/register" className="hover:text-emerald-400">
                        Create account
                    </Link>
                    <Link href="/forgot-password" className="hover:text-emerald-400">
                        Forgot password?
                    </Link>
                </div>
            </main>
        </>
    );
}
