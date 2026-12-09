import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import GuestLayout from '../../layouts/GuestLayout';

export default function Register() {
    return (
        <GuestLayout title="Create your account">
            <Form action="/register" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Your name" name="name" autoComplete="name" error={errors.name} />
                        <Field
                            label="Organization"
                            name="organization"
                            autoComplete="organization"
                            error={errors.organization}
                        />
                        <Field label="Email" name="email" type="email" autoComplete="username" error={errors.email} />
                        <Field
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            error={errors.password}
                        />
                        <Field
                            label="Confirm password"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                        />
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            Create account
                        </button>
                        <Link href="/login" className="text-center text-sm text-indigo-600">
                            Already registered? Log in
                        </Link>
                    </>
                )}
            </Form>
        </GuestLayout>
    );
}
