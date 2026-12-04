<?php

declare(strict_types=1);

namespace Pdfblaze\Laravel\Tests;

use Pdfblaze\Binary;
use Pdfblaze\Laravel\PdfblazeServiceProvider;
use Orchestra\Testbench\TestCase as Orchestra;

abstract class TestCase extends Orchestra
{
    protected function getPackageProviders($app): array
    {
        return [PdfblazeServiceProvider::class];
    }

    protected function defineEnvironment($app): void
    {
        $binary = getenv('PDFBLAZE_BINARY') ?: __DIR__.'/../../../target/release/'.Binary::name();
        if (! is_executable($binary)) {
            $this->markTestSkipped("No pdfblaze binary at {$binary}; build it with `cargo build --release`.");
        }
        $app['config']->set('pdfblaze.binary', $binary);
        $app['config']->set('pdfblaze.fonts', [__DIR__.'/../../../tests/fonts', __DIR__.'/does-not-exist']);
        $app['config']->set('view.paths', [__DIR__.'/views']);
    }
}
