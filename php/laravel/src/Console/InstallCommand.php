<?php

declare(strict_types=1);

namespace Pdfblaze\Laravel\Console;

use Pdfblaze\Exception\PdfblazeException;
use Pdfblaze\Installer;
use Illuminate\Console\Command;

/**
 * Installs the pdfblaze binary of the release that sundarshahi/pdfblaze belongs to, for this platform.
 */
final class InstallCommand extends Command
{
    protected $signature = 'pdfblaze:install {directory? : Where to put the binary; by default where the engine finds it}';

    protected $description = 'Install the pdfblaze binary for this platform';

    public function handle(): int
    {
        $directory = $this->argument('directory');
        try {
            $path = (new Installer)->install(is_string($directory) ? $directory : null);
        } catch (PdfblazeException $exception) {
            $this->components->error($exception->getMessage());

            return self::FAILURE;
        }
        $this->components->info("The pdfblaze binary is installed at {$path}.");

        return self::SUCCESS;
    }
}
