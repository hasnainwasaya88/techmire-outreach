import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import GuestLayout from '../../layouts/GuestLayout';

export default function Login({ registration_open }: { registration_open: boolean }) {
    return (
        <GuestLayout title="Log in">
            <Form action="/login" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" name="email" type="email" autoComplete="username" error={errors.email} />
                        <Field
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2 text-sm text-slate-600">
                            <input type="checkbox" name="remember" value="true" /> Remember me
                        </label>
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            Log in
                        </button>
                        <div className="flex justify-between text-sm">
                            <Link href="/forgot-password" className="text-indigo-600">
                                Forgot password?
                            </Link>
                            {registration_open && (
                                <Link href="/register" className="text-indigo-600">
                                    Create an account
                                </Link>
                            )}
                        </div>
                    </>
                )}
            </Form>
        </GuestLayout>
    );
}
